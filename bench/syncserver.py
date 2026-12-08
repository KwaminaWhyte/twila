# Test server for examples/notes.twl (the Phase 4 offline sync demo).
# POST /notes {"id", "text"} stores a note; the same id twice is stored once,
# so a retry after a lost answer can't make a duplicate. GET /notes lists them.
import http.server, json
NOTES = {}
class H(http.server.BaseHTTPRequestHandler):
    def do_POST(self):
        n = int(self.headers.get("Content-Length", 0))
        note = json.loads(self.rfile.read(n))
        new = note["id"] not in NOTES
        NOTES[note["id"]] = note["text"]
        print("note", "new" if new else "repeat", note["id"], note["text"], flush=True)
        self.send(200, json.dumps({"ok": True}).encode())
    def do_GET(self):
        self.send(200, json.dumps(NOTES).encode())
    def send(self, code, b):
        self.send_response(code); self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(b))); self.end_headers(); self.wfile.write(b)
    def log_message(self, *a): pass
http.server.ThreadingHTTPServer(("127.0.0.1", 8788), H).serve_forever()
