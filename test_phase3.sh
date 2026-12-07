#!/usr/bin/env bash
cd /mnt/c/Users/ksang/Desktop/code/deepseek_workspace/honeypot
export HONEYPOT_SALT=test
export HONEYPOT_PUBLISH_INTERVAL_SECS=2
./target/debug/honeypot > /tmp/honeypot.log 2>&1 &
HPID=$!
sleep 1

SID=$(curl -s http://localhost:3001/admin/panel | grep -o '<code>[^<]*</code>' | sed 's/<[^>]*>//g')
echo "sid=$SID"
curl -s -X POST http://localhost:3001/admin/auth/submit -d "sid=$SID&stage=1&history=2066 Orion secured the Belt" > /dev/null
echo "submitted"

sleep 4

echo "=== scheduler ログ ==="
grep -i "publisher\|published\|retained\|pending" /tmp/honeypot.log

kill $HPID 2>/dev/null || true
pkill -f target/debug/honeypot 2>/dev/null || true
echo "DONE"
