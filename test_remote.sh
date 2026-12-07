#!/usr/bin/env bash
HOST=ik1-217-78620.vs.sakura.ne.jp

echo "=== 1. HTTP 8080 ルート ==="
curl -s http://$HOST:8080/ | head -3
echo

echo "=== 2. robots.txt ==="
curl -s http://$HOST:8080/robots.txt
echo

echo "=== 3. 偽 .env ==="
curl -s http://$HOST:8080/.env
echo

echo "=== 4. 管理画面パネル ==="
SID=$(curl -s http://$HOST:8080/admin/panel | grep -o '<code>[^<]*</code>' | sed 's/<[^>]*>//g')
echo "sid=$SID"

echo "=== 5. 認証チャレンジ stage1 ==="
curl -s "http://$HOST:8080/admin/auth?sid=$SID&stage=1" | grep -o '<strong>[0-9]* year(s)</strong>'
echo

echo "=== 6. 興亡史投稿 ==="
curl -s -X POST http://$HOST:8080/admin/auth/submit -d "sid=$SID&stage=1&history=2066 the frontier burned" | grep -o '<strong>[0-9]* year(s)</strong>'
echo

echo "=== 7. SSH バナー (2222) ==="
timeout 3 ssh -p 2222 -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o PreferredAuthentications=none root@$HOST 2>&1 | head -3
echo

echo "=== 8. /stats 無認証（404 期待） ==="
curl -s -o /dev/null -w "HTTP %{http_code}\n" http://$HOST:8080/stats
echo
