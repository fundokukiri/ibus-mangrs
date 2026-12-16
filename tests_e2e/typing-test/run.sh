#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
# Copyright (C) 2026 Fundoku
# Gõ text.txt vào app đang focus. Chỉ cần chọn tốc độ.
#
#   ./run.sh            60ms mỗi phím (mặc định)
#   ./run.sh 120        120ms mỗi phím
#   ./run.sh 120,60,20  gõ lại ở 3 mức, mỗi mức có nhãn [[120]] trong chữ
#   ./run.sh 60 --delay 0        bỏ đếm ngược 5 giây
#   ./run.sh 60 --file cases.txt dùng file khác
#   ./run.sh 60 --dry-run        xem trước, không gõ
#
# Trước khi chạy: chọn mode trong cửa sổ cài đặt MăngRS, rồi bấm Enter ở đây và
# click sang app muốn test — tool đếm ngược 5 giây rồi gõ.
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")"

BIN=./typing-test
if [ ! -x "$BIN" ]; then
    echo "chưa có $BIN, đang build..."
    cargo build --release
    cp target/release/typing-test "$BIN"
fi

case "${1:-}" in
    -h|--help|help)
        awk 'NR > 1 && /^#/ { sub(/^# ?/, ""); print; next } NR > 1 { exit }' "$0"
        exit 0 ;;
    ""|-*) SPEEDS=60 ;;
    *)     SPEEDS="$1"; shift ;;
esac

exec "$BIN" --file text.txt --speeds "$SPEEDS" "$@"
