#!/usr/bin/env node
/**
 * Bot luyện tập BOTfest — Node.js, zero dependency.
 *
 * Vì sao có bản JS này: Device Guard trên máy này chặn MỌI binary tự build
 * (kể cả DLL Rust), nên bot Rust không chạy được khi luyện tập tại chỗ.
 * Node.js thì chạy được (server game cùng runtime), nên đây là bản dùng để
 * đấu tập + đo hiệu năng thật. Bot thi đấu vẫn là bản Rust.
 *
 * Kiến trúc tương ứng bản Rust, rút gọn:
 *   net      — đọc dòng JSON qua socket, buffer theo '\n'
 *   world    — mảng phẳng 1D: danger/closing/occupied
 *   rules    — điều kiện luật (đơn, pick, lift, kho)
 *   decide   — thoát hiểm → Thu ngân → Nhân viên → Bảo vệ
 *   perf     — đo parse / decide / send mỗi tick
 *
 * Dùng:
 *   node bot.js --host 127.0.0.1 --port 5000 --team "Doi A" [--verbose]
 */

'use strict';

const net = require('node:net');
const { performance } = require('node:perf_hooks');

// ---------------------------------------------------------------------------
// Tham số dòng lệnh
// ---------------------------------------------------------------------------

function parseArgs(argv) {
  const a = { host: '127.0.0.1', port: 5000, team: 'JSBot', verbose: false };
  for (let i = 0; i < argv.length; i++) {
    switch (argv[i]) {
      case '--host': a.host = argv[++i]; break;
      case '--port': a.port = Number(argv[++i]) || 5000; break;
      case '--team': a.team = argv[++i]; break;
      case '--verbose': case '-v': a.verbose = true; break;
      case '--help': case '-h':
        console.log('node bot.js [--host ip] [--port n] [--team ten] [--verbose]');
        process.exit(0);
    }
  }
  return a;
}

const ARGS = parseArgs(process.argv.slice(2));

// ---------------------------------------------------------------------------
// Thống kê hiệu năng
// ---------------------------------------------------------------------------

const perf = {
  ticks: 0,
  parseUs: 0, parseMax: 0,
  decideUs: 0, decideMax: 0,
  sendUs: 0, sendMax: 0,
  totalUs: 0, totalMax: 0,
  bytesIn: 0,
  lastReport: performance.now(),
};

function record(key, us) {
  perf[key + 'Us'] += us;
  perf[key + 'Max'] = Math.max(perf[key + 'Max'], us);
}

function reportPerf() {
  const now = performance.now();
  if (now - perf.lastReport < 5000 || perf.ticks === 0) return;
  const n = perf.ticks;
  const f = (v) => (v / n).toFixed(0);
  console.error(
    `[perf] ${n} tick | parse ${f(perf.parseUs)}us (max ${perf.parseMax}) ` +
    `| decide ${f(perf.decideUs)}us (max ${perf.decideMax}) ` +
    `| send ${f(perf.sendUs)}us | total ${f(perf.totalUs)}us (max ${perf.totalMax}) ` +
    `| ${(perf.bytesIn / n / 1024).toFixed(1)} KB/tick`
  );
  perf.ticks = 0;
  perf.parseUs = perf.decideUs = perf.sendUs = perf.totalUs = 0;
  perf.parseMax = perf.decideMax = perf.sendMax = perf.totalMax = 0;
  perf.bytesIn = 0;
  perf.lastReport = now;
}

// ---------------------------------------------------------------------------
// Net — buffer theo dòng
// ---------------------------------------------------------------------------

class Conn {
  constructor(socket) {
    this.sock = socket;
    this.buf = '';
    this.handlers = {};
    socket.setNoDelay(true);
    socket.setEncoding('utf8');
    socket.on('data', (chunk) => {
      this.buf += chunk;
      let idx;
      while ((idx = this.buf.indexOf('\n')) >= 0) {
        const line = this.buf.slice(0, idx);
        this.buf = this.buf.slice(idx + 1);
        if (line) this.onLine(line);
      }
    });
    socket.on('close', () => { if (this.handlers.close) this.handlers.close(); });
    socket.on('error', (e) => console.error('[net]', e.message));
  }

  onLine(line) {
    const t0 = performance.now();
    let msg;
    try {
      msg = JSON.parse(line);
    } catch (e) {
      console.error('[net] bo qua dong loi:', e.message);
      return;
    }
    perf.bytesIn += line.length + 1;
    const t1 = performance.now();
    record('parse', (t1 - t0) * 1000);
    if (this.handlers.msg) this.handlers.msg(msg, (t1 - t0) * 1000);
  }

  send(obj) {
    const t0 = performance.now();
    this.sock.write(JSON.stringify(obj) + '\n');
    const t1 = performance.now();
    record('send', (t1 - t0) * 1000);
    return t1 - t0;
  }
}

// ---------------------------------------------------------------------------
// World — mảng phẳng
// ---------------------------------------------------------------------------

function makeWorld() {
  return {
    w: 0, h: 0,
    cells: new Uint8Array(0),
    danger: new Uint8Array(0),
    closing: new Uint8Array(0),
    occupied: new Uint8Array(0),
    storeMaxY: 11,
    checkoutMinY: 12,
  };
}

// Mã ô: 0=free 1=shelf 2=counter 3=blocked 4=box 5=kho 6=elevator 7=unknown
const CHAR2CELL = { '.': 0, S: 1, C: 2, '#': 3, x: 4, K: 5, E: 6, '?': 7 };
const WALKABLE = new Uint8Array([1, 0, 0, 0, 1, 1, 1, 1]); // free,box,kho,elevator,unknown

function rebuild(W, s) {
  const w = s.width, h = s.height;
  if (W.w !== w || W.h !== h) {
    W.w = w; W.h = h;
    const n = w * h;
    W.cells = new Uint8Array(n);
    W.danger = new Uint8Array(n);
    W.closing = new Uint8Array(n);
    W.occupied = new Uint8Array(n);
  }
  const n = w * h;
  W.danger.fill(0); W.closing.fill(0); W.occupied.fill(0);
  W.storeMaxY = s.zones.storeMaxY;
  W.checkoutMinY = s.zones.checkoutMinY;

  for (let y = 0; y < h; y++) {
    const row = s.map[y] || '';
    const base = y * w;
    for (let x = 0; x < w; x++) {
      const c = row[x];
      W.cells[base + x] = CHAR2CELL[c] !== undefined ? CHAR2CELL[c] : 3;
    }
  }

  const mark = (arr, x, y) => {
    if (x >= 0 && y >= 0 && x < w && y < h) arr[y * w + x] = 1;
  };

  for (const leak of s.leaks) for (const c of leak.cells) mark(W.danger, c.x, c.y);
  for (const fire of s.fires || []) for (const c of fire.cells) mark(W.danger, c.x, c.y);
  for (const zap of s.zaps || []) {
    for (let dy = -zap.radius; dy <= zap.radius; dy++)
      for (let dx = -zap.radius; dx <= zap.radius; dx++)
        mark(W.danger, zap.x + dx, zap.y + dy);
  }

  for (const u of s.units) mark(W.occupied, u.x, u.y);

  if (s.zone.warn) {
    const lv = s.zone.level;
    for (let y = 0; y < h; y++)
      for (let x = 0; x < w; x++)
        if (y === lv || x === lv || x === w - 1 - lv) mark(W.closing, x, y);
  }
}

const idx = (W, x, y) => (x < 0 || y < 0 || x >= W.w || y >= W.h ? -1 : y * W.w + x);
const walkable = (W, x, y) => { const i = idx(W, x, y); return i >= 0 && WALKABLE[W.cells[i]] === 1; };
const safe = (W, x, y) => {
  const i = idx(W, x, y);
  return i >= 0 && WALKABLE[W.cells[i]] === 1 && !W.danger[i] && !W.closing[i];
};
const freeFor = (W, x, y) => {
  const i = idx(W, x, y);
  return i >= 0 && W.cells[i] !== 3 && !W.occupied[i];
};
const isDanger = (W, x, y) => { const i = idx(W, x, y); return i >= 0 && W.danger[i] === 1; };
const isClosing = (W, x, y) => { const i = idx(W, x, y); return i >= 0 && W.closing[i] === 1; };

// ---------------------------------------------------------------------------
// A* — weighted, cost map
// ---------------------------------------------------------------------------

const DIRS = [[0, -1, 'UP'], [0, 1, 'DOWN'], [-1, 0, 'LEFT'], [1, 0, 'RIGHT']];
const BASE = 10;

function buildCost(W, s, team) {
  const n = W.w * W.h;
  const cost = new Uint16Array(n);
  for (let i = 0; i < n; i++) cost[i] = WALKABLE[W.cells[i]] === 1 ? BASE : 0xFFFF;

  for (let i = 0; i < n; i++) {
    if (cost[i] === 0xFFFF) continue;
    if (W.closing[i]) { cost[i] = 0xFFFF; continue; }
    if (W.danger[i]) cost[i] = 0xFFFE;
  }

  const add = (x, y, v) => {
    const i = idx(W, x, y);
    if (i >= 0 && cost[i] !== 0xFFFF) cost[i] = Math.min(cost[i] + v, 0xFFFD);
  };

  for (const e of s.units) {
    if (e.team === team) continue;
    add(e.x, e.y, BASE * 6);
    for (const [dx, dy] of DIRS) add(e.x + dx, e.y + dy, BASE * 2);
  }

  // Làn an toàn rẻ hơn.
  for (let x = 0; x < W.w; x++) {
    const i = idx(W, x, W.storeMaxY);
    if (i >= 0 && cost[i] !== 0xFFFF && cost[i] > BASE / 2) cost[i] -= BASE / 2;
  }

  return cost;
}

/** A* trả {dir, cost} tới goal, hoặc null. */
function astar(W, cost, from, goal, blocked) {
  const n = W.w * W.h;
  const g = new Uint32Array(n).fill(0xFFFFFFFF);
  const prevDir = new Int8Array(n).fill(-1);
  const prev = new Int32Array(n).fill(-1);
  const start = idx(W, from.x, from.y);
  const goalI = idx(W, goal.x, goal.y);
  if (start < 0 || goalI < 0 || cost[goalI] === 0xFFFF) return null;

  const open = [[0, start]];
  g[start] = 0;
  const h = (i) => {
    const x = i % W.w, y = (i / W.w) | 0;
    return (Math.abs(x - goal.x) + Math.abs(y - goal.y)) * BASE * 1.25;
  };

  let iter = 0;
  const maxIter = n * 4;
  while (open.length && iter++ < maxIter) {
    // Lấy node f nhỏ nhất (open nhỏ, lưới 525 ô nên đủ nhanh).
    let bi = 0;
    for (let k = 1; k < open.length; k++) if (open[k][0] < open[bi][0]) bi = k;
    const [, ci] = open.splice(bi, 1)[0];
    if (ci === goalI) {
      // Truy ngược tìm bước đầu.
      let cur = goalI, dir = 'STAY';
      while (prev[cur] >= 0 && prev[cur] !== start) { dir = DIRS[prevDir[cur]][2]; cur = prev[cur]; }
      if (prev[cur] === start) dir = DIRS[prevDir[cur]][2];
      return { dir, cost: g[goalI] };
    }
    const cx = ci % W.w, cy = (ci / W.w) | 0;
    for (let d = 0; d < 4; d++) {
      const [dx, dy] = DIRS[d];
      const nx = cx + dx, ny = cy + dy;
      const ni = idx(W, nx, ny);
      if (ni < 0 || cost[ni] === 0xFFFF) continue;
      if (blocked && blocked(nx, ny) && ni !== goalI) continue;
      const ng = g[ci] + cost[ni];
      if (ng >= g[ni]) continue;
      g[ni] = ng; prev[ni] = ci; prevDir[ni] = d;
      open.push([ng + h(ni), ni]);
    }
  }
  return null;
}

// ---------------------------------------------------------------------------
// Quyết định
// ---------------------------------------------------------------------------

const W = makeWorld();

function moveTarget(unit, dir) {
  const d = DIRS.find((x) => x[2] === dir);
  if (!d) return { x: unit.x, y: unit.y };
  return { x: unit.x + d[0], y: unit.y + d[1] };
}

function escapeStep(W, unit) {
  for (const [dx, dy, name] of DIRS) {
    const x = unit.x + dx, y = unit.y + dy;
    if (safe(W, x, y) && freeFor(W, x, y)) return name;
  }
  let best = 'STAY', bestScore = -1;
  for (const [dx, dy, name] of DIRS) {
    const x = unit.x + dx, y = unit.y + dy;
    if (!walkable(W, x, y)) continue;
    let sc = (safe(W, x, y) ? 10 : 0) + (freeFor(W, x, y) ? 5 : 0);
    if (sc > bestScore) { bestScore = sc; best = name; }
  }
  return best;
}

function handoffTarget(W, manager) {
  for (const dx of [-1, 1]) {
    const x = manager.x + dx, y = manager.y;
    if (walkable(W, x, y) && freeFor(W, x, y)) return { x, y };
  }
  return null;
}

function nearestCounter(s, unit) {
  let best = null, bd = 1e9;
  for (const c of s.counters) {
    if (!c.queue.length) continue;
    if (c.takenBy != null && c.takenBy !== unit.team) continue;
    if (c.lock && c.lock.team === unit.team && c.lock.endsIn > 0) continue;
    const d = Math.abs(c.spot.x - unit.x) + Math.abs(c.spot.y - unit.y);
    if (d < bd) { bd = d; best = c.spot; }
  }
  return best;
}

function nearestNeededShelf(s, unit) {
  const me = s.teams.find((t) => t.id === s.you);
  if (!me) return null;
  let best = null, bd = 1e9;
  for (const sh of s.shelves) {
    if (sh.stock === 0 || sh.egg || sh.busy) continue;
    const need = me.orders.some((o) => (o.items[sh.type] || 0) > o.collected);
    if (!need) continue;
    const d = Math.abs(sh.x - unit.x) + Math.abs(sh.y - unit.y);
    if (d < bd) { bd = d; best = { x: sh.x, y: sh.y }; }
  }
  return best;
}

function nearestBox(W, unit) {
  let best = null, bd = 1e9;
  for (let y = 0; y < W.h; y++) {
    for (let x = 0; x < W.w; x++) {
      if (W.cells[y * W.w + x] !== 4) continue;
      const d = Math.abs(x - unit.x) + Math.abs(y - unit.y);
      if (d < bd) { bd = d; best = { x, y }; }
    }
  }
  return best;
}

function decide(W, s, unit, cost) {
  if (unit.stunned > 0) return 'STAY';

  if (isDanger(W, unit.x, unit.y) || isClosing(W, unit.x, unit.y)) {
    return { move: escapeStep(W, unit) };
  }

  const me = s.teams.find((t) => t.id === s.you);
  const blocked = (x, y) => !freeFor(W, x, y);

  if (unit.role === 'manager') {
    if (unit.order) {
      const c = s.counters[unit.order.counter];
      if (c && (unit.x !== c.spot.x || unit.y !== c.spot.y)) {
        const p = astar(W, cost, unit, c.spot, blocked);
        return p ? { move: p.dir } : 'STAY';
      }
      return 'STAY';
    }
    const spot = nearestCounter(s, unit);
    if (spot) {
      if (unit.x === spot.x && unit.y === spot.y) return 'STAY';
      const p = astar(W, cost, unit, spot, blocked);
      return p ? { move: p.dir } : 'STAY';
    }
    return 'STAY';
  }

  if (unit.role === 'staff') {
    // Đang có hàng → mang về Thu ngân.
    if (unit.basket && Object.keys(unit.basket).length) {
      for (const m of s.units) {
        if (m.team !== s.you || m.role !== 'manager' || !m.order) continue;
        const t = handoffTarget(W, m);
        if (!t) continue;
        if (unit.x === t.x && unit.y === t.y) return 'STAY';
        const p = astar(W, cost, unit, t, blocked);
        if (p) return { move: p.dir };
      }
    }
    // Sát kệ cần lấy → pick.
    if (me && me.orders.length) {
      for (const [dx, dy, name] of DIRS) {
        const x = unit.x + dx, y = unit.y + dy;
        const sh = s.shelves.find((q) => q.x === x && q.y === y);
        if (!sh || sh.stock === 0 || sh.busy || sh.egg) continue;
        if (unit.hasEgg) continue;
        const need = me.orders.some((o) => (o.items[sh.type] || 0) > o.collected);
        if (need) return { pick: name };
      }
      const shelf = nearestNeededShelf(s, unit);
      if (shelf) {
        // Đi tới ô cạnh kệ.
        for (const [dx, dy] of DIRS) {
          const t = { x: shelf.x + dx, y: shelf.y + dy };
          if (!walkable(W, t.x, t.y)) continue;
          const p = astar(W, cost, unit, t, blocked);
          if (p) return { move: p.dir };
        }
      }
    }
    return 'STAY';
  }

  // Bảo vệ: bê thùng vào kho.
  if (unit.carryingBox) {
    for (let k = 0; k < s.kho.w * s.kho.h; k++) {
      const x = s.kho.x + (k % s.kho.w);
      const y = s.kho.y + Math.floor(k / s.kho.w);
      if (unit.x === x && unit.y === y) return 'STAY';
    }
    const t = { x: s.kho.x, y: s.kho.y };
    const p = astar(W, cost, unit, t, blocked);
    if (p) return { move: p.dir };
  } else {
    for (const [dx, dy, name] of DIRS) {
      const i = idx(W, unit.x + dx, unit.y + dy);
      if (i >= 0 && W.cells[i] === 4) return { lift: name };
    }
    const box = nearestBox(W, unit);
    if (box) {
      for (const [dx, dy] of DIRS) {
        const t = { x: box.x + dx, y: box.y + dy };
        if (!walkable(W, t.x, t.y) || !freeFor(W, t.x, t.y)) continue;
        const p = astar(W, cost, unit, t, blocked);
        if (p) return { move: p.dir };
      }
    }
  }
  return 'STAY';
}

// ---------------------------------------------------------------------------
// Vòng lặp trận
// ---------------------------------------------------------------------------

let cfg = null;
let lastTick = null;
let sentThisTick = false;
let myTeam = 1;

const sock = net.connect(ARGS.port, ARGS.host, () => {
  console.error(`[bot] ket noi ${ARGS.host}:${ARGS.port} (${ARGS.team})`);
  sock.write(JSON.stringify({ type: 'login', team: ARGS.team, version: '1.0.5' }) + '\n');
});

const conn = new Conn(sock);

conn.handlers.msg = (msg, parseUs) => {
  if (msg.type === 'welcome') {
    cfg = msg.config;
    myTeam = msg.id;
    console.error(
      `[bot] welcome: server v${msg.version} | doi ${msg.id} (${msg.team}) | ` +
      `map ${cfg.mapId} theme ${cfg.theme} tick ${cfg.tickMs}ms`
    );
    return;
  }
  if (msg.type === 'start') {
    cfg = msg.config;
    lastTick = null;
    console.error('[bot] === tran moi ===');
    return;
  }
  if (msg.type === 'end') {
    console.error(`[bot] === het tran === winner=${msg.winner} (${msg.reason})`);
    lastTick = null;
    return;
  }
  if (msg.type === 'error') {
    console.error('[bot] server loi:', msg.message);
    return;
  }
  if (msg.type !== 'state') return;
  if (msg.status !== 'running' || msg.paused) return;
  if (lastTick === msg.tick) return;
  lastTick = msg.tick;
  sentThisTick = false;
  if (sentThisTick) return;

  const t0 = performance.now();
  rebuild(W, msg);
  const cost = buildCost(W, msg, msg.you);

  const out = {};
  for (const unit of msg.units) {
    if (unit.team !== msg.you) continue;
    const d = decide(W, msg, unit, cost);
    out[unit.name] = d;
  }

  const t1 = performance.now();
  record('decide', (t1 - t0) * 1000);
  sock.write(JSON.stringify(out) + '\n');
  const t2 = performance.now();
  record('send', (t2 - t1) * 1000);
  record('total', (t2 - t0) * 1000 + parseUs);
  perf.ticks++;
  sentThisTick = true;

  if (ARGS.verbose && msg.tick % 100 === 0) {
    const me = msg.teams.find((t) => t.id === msg.you);
    console.error(`[state] tick ${msg.tick} left ${msg.ticksLeft} money $${me ? me.money : '?'}`);
  }
  reportPerf();
};

conn.handlers.close = () => {
  console.error('[bot] ket thuc');
  process.exit(0);
};
