#!/usr/bin/env bash
# 投稿が docs/YYYY-MM-DD.md として GitHub に公開されるか確認する。
set -euo pipefail

PASS=z1yyMCrgE7nUEJVo
HOST=ik1-217-78620.vs.sakura.ne.jp
KEY="$HOME/.ssh/id_ed25519_sakura"
ENV=/opt/honeypot/honeypot.env

echo "== shorten publish interval to 10s =="
ssh -i "$KEY" "ubuntu@$HOST" "echo $PASS | sudo -S sed -i 's/^HONEYPOT_PUBLISH_INTERVAL_SECS=.*/HONEYPOT_PUBLISH_INTERVAL_SECS=10/' $ENV && echo $PASS | sudo -S systemctl restart honeypot" 2>&1 | tail -1
sleep 2

SID="test-publish-$(date +%s)"
echo "== create session $SID =="
curl -s -o /dev/null -w "panel: %{http_code}\n" "http://$HOST:8080/admin/panel?sid=$SID"

echo "== submit stage 10 =="
curl -s -o /dev/null -w "submit: %{http_code}\n" -X POST "http://$HOST:8080/admin/auth/submit" \
  --data-urlencode "sid=$SID" \
  --data-urlencode "stage=10" \
  --data-urlencode "history=autotest $(date -u +%FT%TZ)"

echo "== wait for publish batch =="
sleep 16

DATE=$(date -u +%F)
echo "== check docs/$DATE.md on GitHub =="
curl -s "https://api.github.com/repos/elicia-fontain/honeypot/contents/docs/$DATE.md" | grep -E '"(name|size|message)"' | head -3

echo "== restore publish interval to 21600s =="
ssh -i "$KEY" "ubuntu@$HOST" "echo $PASS | sudo -S sed -i 's/^HONEYPOT_PUBLISH_INTERVAL_SECS=.*/HONEYPOT_PUBLISH_INTERVAL_SECS=21600/' $ENV && echo $PASS | sudo -S systemctl restart honeypot" 2>&1 | tail -1
