#!/usr/bin/env bash
# GitHub 公開用の認証情報をサーバーの .env に設定する。
set -euo pipefail

GH=/home/elicia/.local/bin/gh
SSH_KEY="$HOME/.ssh/id_ed25519_sakura"
REMOTE=ubuntu@ik1-217-78620.vs.sakura.ne.jp

TOKEN=$(GH_CONFIG_DIR=/home/elicia/.config/gh "$GH" auth token)
printf 'GITHUB_TOKEN=%s\nGITHUB_OWNER=elicia-fontain\nGITHUB_REPO=honeypot\n' "$TOKEN" > /tmp/honeypot_gh.env

scp -i "$SSH_KEY" /tmp/honeypot_gh.env "$REMOTE:/tmp/honeypot_gh.env" >/dev/null
rm -f /tmp/honeypot_gh.env

ssh -i "$SSH_KEY" "$REMOTE" 'echo z1yyMCrgE7nUEJVo | sudo -S sh -c '"'"'
ENV=/opt/honeypot/honeypot.env
if ! grep -q "^GITHUB_TOKEN=" "$ENV"; then
  cat /tmp/honeypot_gh.env >> "$ENV"
fi
rm -f /tmp/honeypot_gh.env
chown honeypot:honeypot "$ENV"
chmod 600 "$ENV"
systemctl restart honeypot
'"'" 2>&1 | tail -2

ssh -i "$SSH_KEY" "$REMOTE" 'echo z1yyMCrgE7nUEJVo | sudo -S grep -c "^GITHUB_" /opt/honeypot/honeypot.env' 2>&1 | tail -1
