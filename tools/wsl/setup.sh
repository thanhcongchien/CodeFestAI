#!/usr/bin/env bash
# Cài môi trường build bot Rust BOTfest trong WSL2 (Ubuntu/Debian).
#
# Vì sao cần WSL: Smart App Control trên Windows chặn mọi file không ký số,
# gồm cả rust-lld (linker) nên không build được .exe trên Windows. Binary
# Linux (ELF) chạy trong máy ảo WSL2 nên không chịu chính sách đó.
#
# Dùng:  bash setup.sh
set -euo pipefail

WIN_PROJECT="/mnt/d/UnityProjects/CodeFest2026"
DEST="$HOME/CodeFestAI"

say() { printf '\n\033[1;36m== %s ==\033[0m\n' "$1"; }
ok()  { printf '  \033[32mOK\033[0m %s\n' "$1"; }
warn(){ printf '  \033[33m!\033[0m %s\n' "$1"; }

# ---------------------------------------------------------------------------
say "1. Kiểm tra môi trường"
# ---------------------------------------------------------------------------
. /etc/os-release 2>/dev/null || true
echo "  Distro : ${PRETTY_NAME:-unknown}"
echo "  Kernel : $(uname -r)"
echo "  Arch   : $(uname -m)"
ok "WSL2 đang chạy"

# ---------------------------------------------------------------------------
say "2. Cài gói hệ thống cần thiết"
# ---------------------------------------------------------------------------
export DEBIAN_FRONTEND=noninteractive
sudo apt-get update -qq
sudo apt-get install -y -qq \
  build-essential curl ca-certificates pkg-config git \
  >/dev/null 2>&1
ok "build-essential, curl, git"

# ---------------------------------------------------------------------------
say "3. Cài Rust (nếu chưa có)"
# ---------------------------------------------------------------------------
if command -v cargo >/dev/null 2>&1; then
  ok "cargo đã có: $(cargo --version)"
else
  curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal
  # shellcheck disable=SC1091
  . "$HOME/.cargo/env"
  ok "Đã cài $(cargo --version)"
fi
# shellcheck disable=SC1091
[ -f "$HOME/.cargo/env" ] && . "$HOME/.cargo/env"

# ---------------------------------------------------------------------------
say "4. Cài Node.js (để chạy server luyện tập trong WSL)"
# ---------------------------------------------------------------------------
if command -v node >/dev/null 2>&1 && [ "$(node -v | sed 's/v\([0-9]*\).*/\1/')" -ge 18 ]; then
  ok "node đã có: $(node -v)"
else
  curl -fsSL https://deb.nodesource.com/setup_20.x | sudo -E bash - >/dev/null 2>&1
  sudo apt-get install -y -qq nodejs >/dev/null 2>&1
  ok "Đã cài node $(node -v)"
fi

# ---------------------------------------------------------------------------
say "5. Copy project sang filesystem Linux (build nhanh hơn /mnt/d nhiều)"
# ---------------------------------------------------------------------------
if [ ! -d "$WIN_PROJECT/CodeFestAI" ]; then
  warn "Không thấy $WIN_PROJECT/CodeFestAI"
  exit 1
fi
mkdir -p "$DEST"
# Chỉ copy phần cần build, bỏ target/ cũ.
rsync -a --delete --exclude target --exclude .git \
  "$WIN_PROJECT/CodeFestAI/" "$DEST/"
ok "Đã copy sang $DEST"

# ---------------------------------------------------------------------------
say "6. Build"
# ---------------------------------------------------------------------------
cd "$DEST"
cargo build --release 2>&1 | tail -5
ok "Binary: $DEST/target/release/CodeFestAI"

# ---------------------------------------------------------------------------
say "7. Chạy test"
# ---------------------------------------------------------------------------
cargo test --release 2>&1 | tail -20 || warn "Test có fail — xem log ở trên"

# ---------------------------------------------------------------------------
say "XONG"
# ---------------------------------------------------------------------------
cat <<EOF

Bước tiếp theo — chạy 2 bot tự đấu:

  # Terminal WSL 1: server game
  cd "$WIN_PROJECT/BOTfest-LuyenTap-v1.0.5"
  node server.js --auto

  # Terminal WSL 2 và 3: hai bot
  cd "$DEST"
  ./target/release/CodeFestAI --host 127.0.0.1 --port 5000 --team "Doi A" --verbose
  ./target/release/CodeFestAI --host 127.0.0.1 --port 5000 --team "Doi B" --verbose

Xem trận trên trình duyệt Windows: http://localhost:8090

Sau khi sửa code trên Windows, đồng bộ lại rồi build:

  rsync -a --delete --exclude target --exclude .git \\
    "$WIN_PROJECT/CodeFestAI/" "$DEST/"
  cd "$DEST" && cargo build --release

EOF
