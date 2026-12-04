# Test payment server. Mode set by POST /mode with body: ok | error | slow | garbage
import http.server, json, time, sys
MODE = {"m": "ok"}
class H(http.server.BaseHTTPRequestHandler):
    def do_POST(self):
        n = int(self.headers.get("Content-Length", 0))
        body = self.rfile.read(n)
        if self.path == "/mode":
            MODE["m"] = body.decode().strip(); return self.send(200, b"ok", "text/plain")
        print("pay", MODE["m"], body.decode(), flush=True)
        m = MODE["m"]
        if m == "ok":
            time.sleep(1.0)
            self.send(200, json.dumps({"id": "r-777", "total": "GHS 295.00"}).encode())
        elif m == "error":
            self.send(402, json.dumps({"error": "insufficient funds"}).encode())
        elif m == "slow":
            time.sleep(60); self.send(200, b"{}")
        elif m == "garbage":
            self.send(200, b'{"id": 5}')
    def send(self, code, b, ct="application/json"):
        try:
            self.send_response(code); self.send_header("Content-Type", ct)
            self.send_header("Content-Length", str(len(b))); self.end_headers(); self.wfile.write(b)
        except BrokenPipeError:
            pass
    def log_message(self, *a): pass
http.server.ThreadingHTTPServer(("127.0.0.1", 8787), H).serve_forever()
