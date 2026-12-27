#!/usr/bin/env bash
# Signs with a timestamp from OpenSSL's own timestamp authority, served on this computer.
# Needs openssl and python3. Everything stays in a temporary folder.
set -euo pipefail
cd "$(dirname "$0")/../../.."
work="$(mktemp -d)"
server=""
trap '[ -z "$server" ] || kill "$server"; rm -rf "$work"' EXIT
openssl req -x509 -newkey rsa:2048 -nodes -keyout "$work/tsa.key" -out "$work/tsa.pem" -days 30 -subj "/CN=TSA test" \
  -addext "extendedKeyUsage=critical,timeStamping" -addext "keyUsage=critical,digitalSignature" 2> /dev/null
echo 01 > "$work/serial"
cat > "$work/tsa.cnf" <<CNF
[tsa]
default_tsa = t
[t]
serial = $work/serial
signer_cert = $work/tsa.pem
signer_key = $work/tsa.key
signer_digest = sha256
default_policy = 1.2.3.4.1
digests = sha256
CNF
cat > "$work/serve.py" <<'PY'
import http.server, subprocess, sys
work = sys.argv[1]
class H(http.server.BaseHTTPRequestHandler):
    def do_POST(self):
        open(work + "/q", "wb").write(self.rfile.read(int(self.headers["content-length"])))
        subprocess.run(["openssl", "ts", "-reply", "-config", work + "/tsa.cnf", "-queryfile", work + "/q", "-out", work + "/r"], check=True)
        body = open(work + "/r", "rb").read()
        self.send_response(200)
        self.send_header("content-type", "application/timestamp-reply")
        self.send_header("content-length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)
s = http.server.HTTPServer(("127.0.0.1", 0), H)
open(work + "/port", "w").write(str(s.server_port))
s.serve_forever()
PY
python3 "$work/serve.py" "$work" 2> /dev/null &
server=$!
for _ in $(seq 50); do [ -s "$work/port" ] && break; sleep 0.1; done
NEXUS_TSA_URL="http://127.0.0.1:$(cat "$work/port")" "${1:-cargo}" test -p pdfcraft-ui-egui --lib another_makers_server_is_understood -- --ignored
openssl ts -verify -queryfile "$work/q" -in "$work/r" -CAfile "$work/tsa.pem"
