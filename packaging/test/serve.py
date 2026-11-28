"""Static file server for the installer tests.

Serves the current folder on 127.0.0.1:<port>, and answers any path under
/redirect/ with a 302 to the same path without that prefix, like
getlockpick.com/dl redirects to GitHub Releases.
Usage: python serve.py <port>
"""
import http.server
import sys


class Handler(http.server.SimpleHTTPRequestHandler):
    def do_GET(self):
        if self.path.startswith("/redirect/"):
            self.send_response(302)
            self.send_header("Location", self.path[len("/redirect"):])
            self.end_headers()
            return
        super().do_GET()

    def log_message(self, *args):
        pass


http.server.ThreadingHTTPServer(("127.0.0.1", int(sys.argv[1])), Handler).serve_forever()
