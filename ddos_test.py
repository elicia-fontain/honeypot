#!/usr/bin/env python3
import http.client
import socket
import threading
import time

HOST = "ik1-217-78620.vs.sakura.ne.jp"
PORT = 8080


def burst(n, ua_prefix, rotate=True):
    results = {"200": 0, "429": 0, "other": 0, "error": 0}
    lock = threading.Lock()

    def worker(i):
        ua = f"{ua_prefix}-{i}" if rotate else ua_prefix
        try:
            conn = http.client.HTTPConnection(HOST, PORT, timeout=10)
            conn.request("GET", "/", headers={"User-Agent": ua})
            resp = conn.getresponse()
            status = resp.status
            resp.read()
            conn.close()
            with lock:
                if status == 200:
                    results["200"] += 1
                elif status == 429:
                    results["429"] += 1
                else:
                    results["other"] += 1
        except Exception:
            with lock:
                results["error"] += 1

    threads = [threading.Thread(target=worker, args=(i,)) for i in range(n)]
    start = time.time()
    for t in threads:
        t.start()
    for t in threads:
        t.join()
    return results, time.time() - start


print("== oversized body (70KB) ==")
try:
    conn = http.client.HTTPConnection(HOST, PORT, timeout=15)
    body = "x" * (70 * 1024)
    conn.request("POST", "/admin/auth/submit", body=body,
                 headers={"Content-Type": "application/x-www-form-urlencoded",
                          "User-Agent": "oversize-test"})
    resp = conn.getresponse()
    print(f"  status={resp.status}")
    resp.read()
    conn.close()
except Exception as ex:
    print(f"  error: {ex}")

print("== burst: 100 concurrent, same UA ==")
r, e = burst(100, "ddos-same-ua", rotate=False)
print(f"  {e:.2f}s {r}")

print("== burst: 100 concurrent, rotating UA ==")
r, e = burst(100, "ddos-rotating-ua", rotate=True)
print(f"  {e:.2f}s {r}")

print("== slowloris (10 half-open connections, 10s) ==")
socks = []
for _ in range(10):
    try:
        s = socket.socket()
        s.settimeout(5)
        s.connect((HOST, PORT))
        s.send(b"GET / HTTP/1.1\r\nHost: slow\r\n")
        socks.append(s)
    except Exception as ex:
        print(f"  connect error: {ex}")
        break
print(f"  opened {len(socks)} half-open connections; holding 10s")
time.sleep(10)

print("== server responsive after slowloris? ==")
try:
    conn = http.client.HTTPConnection(HOST, PORT, timeout=10)
    conn.request("GET", "/", headers={"User-Agent": "after-slowloris"})
    resp = conn.getresponse()
    print(f"  status={resp.status}")
    resp.read()
    conn.close()
except Exception as ex:
    print(f"  error: {ex}")

for s in socks:
    try:
        s.close()
    except Exception:
        pass
