//! Layer 1 — Kết nối & I/O.
//!
//! Hai luồng tách biệt:
//! - **Reader thread** sở hữu nửa đọc của socket, parse từng dòng JSON và ghi
//!   `state` mới nhất vào slot chia sẻ. State cũ bị **ghi đè** (newest-wins) nên
//!   bot không bao giờ "đánh lệch nhịp quá khứ" khi tụt lại.
//! - **Main thread** chỉ lấy state mới nhất, tính toán, ghi lệnh.
//!
//! Bộ đệm được tái sử dụng: reader giữ đúng một `line_buf` suốt trận.

use std::io::{self, BufRead, BufReader, Write};
use std::net::{Shutdown, TcpStream, ToSocketAddrs};
use std::sync::mpsc::{Receiver, SyncSender, sync_channel};
use std::sync::{Arc, Condvar, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use crate::protocol::{End, ServerMessage, Start, State, Welcome};

/// Sự kiện điều khiển (không phải trạng thái tick).
///
/// `Start` bọc `Box` vì `Config` khá lớn — tránh phình kích thước enum.
#[derive(Debug)]
pub enum Event {
    Welcome(Box<Welcome>),
    Start(Box<Start>),
    End(End),
    Error(String),
    Pause,
    Resume,
    /// Reader thread dừng: EOF, lỗi socket, hoặc bị kick.
    Disconnected,
}

/// `state` kèm thời điểm nhận — dùng để đo độ trễ đường ống.
#[derive(Clone, Debug)]
pub struct StateEnvelope {
    pub state: State,
    pub received_at: Instant,
    /// Tăng dần mỗi state; dùng để không trả cùng một state hai lần.
    pub seq: u64,
}

#[derive(Default)]
struct Slot {
    latest: Option<StateEnvelope>,
    /// Reader đã dừng → main không chờ vô hạn nữa.
    closed: bool,
}

/// Kết nối tới server: reader thread + writer trên main thread.
pub struct Net {
    slot: Arc<(Mutex<Slot>, Condvar)>,
    events: Receiver<Event>,
    writer: TcpStream,
    last_seq: u64,
    reader: Option<thread::JoinHandle<()>>,
}

impl Net {
    /// Mở socket, khởi động reader thread. Không bật Nagle để lệnh đi ngay.
    pub fn connect(host: &str, port: u16) -> io::Result<Self> {
        let addr = (host, port).to_socket_addrs()?.next().ok_or_else(|| {
            io::Error::new(io::ErrorKind::NotFound, "khong phan giai duoc dia chi")
        })?;

        let writer = TcpStream::connect_timeout(&addr, Duration::from_secs(5))?;
        writer.set_nodelay(true)?;
        writer.set_write_timeout(Some(Duration::from_secs(5)))?;

        let reader_stream = writer.try_clone()?;
        reader_stream.set_read_timeout(None)?;

        let slot = Arc::new((Mutex::new(Slot::default()), Condvar::new()));
        // Kênh sự kiện nhỏ: sự kiện điều khiển rất thưa so với 10 state/giây.
        let (tx, rx) = sync_channel::<Event>(64);

        let slot_for_reader = Arc::clone(&slot);
        let handle = thread::Builder::new()
            .name("net-reader".into())
            .spawn(move || reader_loop(reader_stream, slot_for_reader, tx))?;

        Ok(Self {
            slot,
            events: rx,
            writer,
            last_seq: 0,
            reader: Some(handle),
        })
    }

    /// Gửi một message đã serialize, kèm `\n`.
    pub fn send(&mut self, msg: &impl serde::Serialize) -> io::Result<()> {
        let mut line = serde_json::to_vec(msg)?;
        line.push(b'\n');
        self.writer.write_all(&line)?;
        self.writer.flush()
    }

    /// Gửi một dòng JSON thô, kèm `\n`.
    pub fn send_raw(&mut self, line: &str) -> io::Result<()> {
        self.writer.write_all(line.as_bytes())?;
        self.writer.write_all(b"\n")?;
        self.writer.flush()
    }

    /// Lấy sự kiện điều khiển nếu có (không chặn).
    pub fn try_recv_event(&self) -> Option<Event> {
        self.events.try_recv().ok()
    }

    /// Chờ sự kiện điều khiển tối đa `timeout`.
    pub fn recv_event(&self, timeout: Duration) -> Option<Event> {
        self.events.recv_timeout(timeout).ok()
    }

    /// Lấy `state` mới nhất, chờ tối đa `timeout`.
    ///
    /// Nếu trong lúc chờ có nhiều state đến, chỉ state **cuối** được trả về —
    /// state trung gian bị reader ghi đè, đúng ý "xử lý trạng thái mới nhất".
    pub fn next_state(&mut self, timeout: Duration) -> Option<StateEnvelope> {
        let (lock, cv) = &*self.slot;
        let deadline = Instant::now() + timeout;

        let mut guard = lock.lock().unwrap_or_else(|e| e.into_inner());
        loop {
            if let Some(env) = guard.latest.take()
                && env.seq > self.last_seq
            {
                self.last_seq = env.seq;
                return Some(env);
            }
            if guard.closed {
                return None;
            }

            let now = Instant::now();
            if now >= deadline {
                return None;
            }
            let (next_guard, _) = cv
                .wait_timeout(guard, deadline - now)
                .unwrap_or_else(|e| e.into_inner());
            guard = next_guard;
        }
    }

    /// Đóng kết nối và chờ reader thread dừng (dọn dẹp khi thoát).
    pub fn shutdown(&mut self) {
        let _ = self.writer.shutdown(Shutdown::Both);
        if let Some(h) = self.reader.take() {
            let _ = h.join();
        }
    }
}

impl Drop for Net {
    fn drop(&mut self) {
        let _ = self.writer.shutdown(Shutdown::Both);
    }
}

/// Vòng đọc của reader thread. Dùng đúng **một** `line_buf` tái sử dụng.
fn reader_loop(stream: TcpStream, slot: Arc<(Mutex<Slot>, Condvar)>, events: SyncSender<Event>) {
    let mut reader = BufReader::with_capacity(256 * 1024, stream);
    // Dòng `state` thật 50–80 KB; cấp 128 KB và tái sử dụng suốt trận.
    let mut line_buf: Vec<u8> = Vec::with_capacity(128 * 1024);
    let mut seq: u64 = 0;

    loop {
        line_buf.clear();
        match reader.read_until(b'\n', &mut line_buf) {
            Ok(0) => {
                mark_closed(&slot);
                let _ = events.try_send(Event::Disconnected);
                return;
            }
            Ok(_) => {}
            Err(err) => {
                eprintln!("[net] loi doc socket: {err}");
                mark_closed(&slot);
                let _ = events.try_send(Event::Disconnected);
                return;
            }
        }

        if line_buf.last() == Some(&b'\n') {
            line_buf.pop();
        }
        if line_buf.is_empty() {
            continue;
        }

        match serde_json::from_slice::<ServerMessage>(&line_buf) {
            Ok(ServerMessage::State(state)) => {
                seq += 1;
                let env = StateEnvelope {
                    state: *state,
                    received_at: Instant::now(),
                    seq,
                };
                let (lock, cv) = &*slot;
                let mut guard = lock.lock().unwrap_or_else(|e| e.into_inner());
                // Ghi đè: state cũ hơn bị bỏ, main luôn nhận bản mới nhất.
                guard.latest = Some(env);
                cv.notify_one();
            }
            Ok(ServerMessage::Welcome(w)) => {
                let _ = events.try_send(Event::Welcome(Box::new(w)));
            }
            Ok(ServerMessage::Start(s)) => {
                let _ = events.try_send(Event::Start(Box::new(s)));
            }
            Ok(ServerMessage::End(e)) => {
                let _ = events.try_send(Event::End(e));
            }
            Ok(ServerMessage::Error(e)) => {
                let _ = events.try_send(Event::Error(e.message));
            }
            Ok(ServerMessage::Pause) => {
                let _ = events.try_send(Event::Pause);
            }
            Ok(ServerMessage::Resume) => {
                let _ = events.try_send(Event::Resume);
            }
            Ok(ServerMessage::Unknown) => {}
            Err(err) => {
                // Không panic: server có thể thêm message mới mà bot cũ chưa biết.
                eprintln!(
                    "[net] bo qua dong khong parse duoc ({} byte): {err}",
                    line_buf.len()
                );
            }
        }
    }
}

fn mark_closed(slot: &Arc<(Mutex<Slot>, Condvar)>) {
    let (lock, cv) = &**slot;
    let mut guard = lock.lock().unwrap_or_else(|e| e.into_inner());
    guard.closed = true;
    cv.notify_all();
}
