#!/bin/sh
# Compile the simulator to WebAssembly and fold everything into one page: dist/index.html.
# Needs only rustup's cargo; the page then works offline and from file://.
set -eu
cd "$(dirname "$0")"
rustup target list --installed | grep -q wasm32-unknown-unknown || rustup target add wasm32-unknown-unknown
cargo build --release --lib --target wasm32-unknown-unknown
wasm=target/wasm32-unknown-unknown/release/primus_motor.wasm
mkdir -p dist
awk -v wasm="$wasm" '
  /<!-- style.css -->/ { print "<style>"; while ((getline line < "web/style.css") > 0) print line; print "</style>"; next }
  /<!-- app.js -->/ {
    printf "<script>const WASM_BASE64=\""
    cmd = "base64 -w0 " wasm; while ((cmd | getline line) > 0) printf "%s", line
    print "\";</script>"
    print "<script>{\n\047use strict\047;"
    n = split("base life paint app", part, " ")
    for (i = 1; i <= n; i++) while ((getline line < ("web/" part[i] ".js")) > 0) print line
    print "}</script>"; next
  }
  { print }' web/index.html > dist/index.html
echo "dist/index.html: $(wc -c < dist/index.html) bytes, wasm $(wc -c < "$wasm")"
