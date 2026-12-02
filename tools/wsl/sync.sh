#!/usr/bin/env bash
# Đồng bộ code từ Windows sang WSL rồi build. Chạy sau mỗi lần sửa trên Windows.
#
# Dùng:  bash sync.sh          # đồng bộ + build
#        bash sync.sh --test   # đồng bộ + build + test
#        bash sync.sh --run    # đồng bộ + build + chạy bot
set -euo pipefail

WIN_PROJECT="/mnt/d/UnityProjects/CodeFest2026"
DEST="$HOME/CodeFestAI"

# shellcheck disable=SC1091
[ -f "$HOME/.cargo/env" ] && . "$HOME/.cargo/env"

printf '\033[1;36m== Dong bo ==\033[0m\n'
rsync -a --delete --exclude target --exclude .git \
  "$WIN_PROJECT/CodeFestAI/" "$DEST/"
echo "  -> $DEST"

printf '\033[1;36m== Build release ==\033[0m\n'
cd "$DEST"
cargo build --release --message-format=short 2>&1 | tail -20
echo "  binary: $DEST/target/release/CodeFestAI"

case "${1:-}" in
  --test)
    printf '\033[1;36m== Test ==\033[0m\n'
    cargo test --release 2>&1 | tail -25
    ;;
  --run)
    printf '\033[1;36m== Chay bot ==\033[0m\n'
    ./target/release/CodeFestAI --host 127.0.0.1 --port 5000 --team "RustBot" --verbose
    ;;
esac
