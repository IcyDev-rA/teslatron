#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "$0")"
PORT="${1:-5173}"
URL="http://localhost:${PORT}"

if [ ! -f "pkg/teslatron_bg.wasm" ]; then
  echo "Prebuilt pkg/teslatron_bg.wasm not found. Running ./build.sh first..."
  ./build.sh
fi

echo "Serving Teslatron at ${URL} (Ctrl+C to stop)"

open_browser() {
  if [ "${NO_OPEN:-0}" = "1" ]; then
    return
  fi
  (
    sleep 0.6
    if command -v xdg-open >/dev/null 2>&1 && [ -n "${DISPLAY:-}${WAYLAND_DISPLAY:-}" ]; then
      xdg-open "${URL}" >/dev/null 2>&1 || true
    elif command -v open >/dev/null 2>&1; then
      open "${URL}" >/dev/null 2>&1 || true
    fi
  ) &
}

if command -v python3 >/dev/null 2>&1; then
  open_browser
  exec python3 -c "
import http.server, socketserver, sys
class Handler(http.server.SimpleHTTPRequestHandler):
    extensions_map = {**http.server.SimpleHTTPRequestHandler.extensions_map, '.js': 'application/javascript', '.mjs': 'application/javascript', '.wasm': 'application/wasm'}
socketserver.TCPServer.allow_reuse_address = True
with socketserver.TCPServer(('', int(sys.argv[1])), Handler) as httpd:
    try:
        httpd.serve_forever()
    except KeyboardInterrupt:
        pass
" "${PORT}"
elif command -v python >/dev/null 2>&1; then
  open_browser
  exec python -m http.server "${PORT}"
elif command -v npx >/dev/null 2>&1; then
  open_browser
  exec npx --yes serve -l "${PORT}" .
else
  echo "Error: Python 3 or Node.js (npx) is required to serve Teslatron locally." >&2
  exit 1
fi
