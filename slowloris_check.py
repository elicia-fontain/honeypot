#!/usr/bin/env python3
import socket
import time

HOST = "ik1-217-78620.vs.sakura.ne.jp"
PORT = 8080

sock = socket.create_connection((HOST, PORT), timeout=25)
# ヘッダーを途中まで送り、意図的に完了させない（Slowloris 模擬）
sock.sendall(b"GET / HTTP/1.1\r\nHost: slowloris\r\n")
start = time.time()
sock.settimeout(25)
try:
    data = sock.recv(1024)
    elapsed = time.time() - start
    if data == b"":
        print(f"OK: server closed connection after {elapsed:.1f}s")
    else:
        print(f"UNEXPECTED: got {len(data)} bytes after {elapsed:.1f}s")
except socket.timeout:
    elapsed = time.time() - start
    print(f"NG: no timeout/close after {elapsed:.1f}s")
finally:
    sock.close()
