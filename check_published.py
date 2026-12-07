#!/usr/bin/env python3
"""GitHub 上の docs/YYYY-MM-DD.md の内容を表示する確認用スクリプト。"""
import base64
import json
import sys
import urllib.request

date = sys.argv[1] if len(sys.argv) > 1 else "2026-12-07"
url = f"https://api.github.com/repos/elicia-fontain/honeypot/contents/docs/{date}.md"
with urllib.request.urlopen(url) as resp:
    data = json.load(resp)
text = base64.b64decode(data["content"]).decode()
print(f"len={len(text)} size={data.get('size')}")
print(text)
