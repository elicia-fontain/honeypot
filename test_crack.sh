#!/usr/bin/env bash
cd /mnt/c/Users/ksang/Desktop/code/deepseek_workspace/honeypot
export HONEYPOT_SALT=test
./target/debug/honeypot > /tmp/honeypot.log 2>&1 &
HPID=$!
sleep 1

echo "=== 1. robots.txt ==="
curl -s http://localhost:3001/robots.txt
echo

echo "=== 2. 偽 .env ==="
curl -s http://localhost:3001/.env
echo

echo "=== 3. パネル（セッション発行） ==="
SID=$(curl -s http://localhost:3001/admin/panel | grep -o '<code>[^<]*</code>' | sed 's/<[^>]*>//g')
echo "sid=$SID"

echo "=== 4. 認証チャレンジ stage1 ==="
curl -s "http://localhost:3001/admin/auth?sid=$SID&stage=1" | grep -o '<strong>[0-9]* year(s)</strong>'
echo

echo "=== 5. 興亡史投稿（1年→2年） ==="
curl -s -X POST http://localhost:3001/admin/auth/submit -d "sid=$SID&stage=1&history=2066 Orion secured the outer Belt" | grep -o '<strong>[0-9]* year(s)</strong>'
echo

echo "=== 6. パストラバーサル ==="
curl -s --path-as-is http://localhost:3001/../../etc/passwd | head -3
echo

echo "=== 7. SQL インジェクション ==="
curl -s "http://localhost:3001/admin/panel?sid=%27%20OR%201=1--" | grep -o 'Session <code>[^<]*</code>'
echo

echo "=== 8. SSH ブルートフォース模擬 ==="
timeout 3 ssh -p 2222 -o PreferredAuthentications=password -o PubkeyAuthentication=no -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null root@localhost 2>&1 | head -5
echo

echo "=== 9. /stats 記録 ==="
curl -s http://localhost:3001/stats
echo

kill $HPID 2>/dev/null || true
pkill -f target/debug/honeypot 2>/dev/null || true
echo "DONE"
