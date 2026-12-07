#!/usr/bin/env bash
cd /mnt/c/Users/ksang/Desktop/code/deepseek_workspace/honeypot
export HONEYPOT_SALT=test
./target/debug/honeypot > /tmp/honeypot.log 2>&1 &
HPID=$!
sleep 1

echo "=== 1. sid エスケープ（XSS 対策） ==="
curl -s --globoff "http://localhost:3001/admin/panel?sid=<script>alert(1)</script>" | grep -o 'Session <code>.*</code>'

echo "=== 2. ボディサイズ制限（70KB POST → 413） ==="
head -c 70000 /dev/zero | tr '\0' 'a' > /tmp/big.txt
curl -s -o /dev/null -w "%{http_code}\n" -X POST http://localhost:3001/admin/auth/submit -H "Content-Type: application/x-www-form-urlencoded" --data-binary @/tmp/big.txt

echo "=== 3. レート制限（10回まで許可 → 以降429） ==="
for i in $(seq 1 13); do
  CODE=$(curl -s -o /dev/null -w "%{http_code}" http://localhost:3001/)
  echo -n "$CODE "
done
echo

kill $HPID 2>/dev/null || true
pkill -f target/debug/honeypot 2>/dev/null || true
echo "DONE"
