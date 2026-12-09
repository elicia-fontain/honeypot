#!/usr/bin/env bash
# GitHub 公開用の認証情報をサーバーの .env に設定する。
set -euo pipefail

: "${HONEYPOT_SUDO_PASS:?Set HONEYPOT_SUDO_PASS for the remote ubuntu user}"

GH=/home/elicia/.local/bin/gh
SSH_KEY="$HOME/.ssh/id_ed25519_sakura"
REMOTE=ubuntu@ik1-217-78620.vs.sakura.ne.jp
ENV=/opt/honeypot/honeypot.env

TOKEN=$(GH_CONFIG_DIR=/home/elicia/.config/gh "$GH" auth token)
printf 'GITHUB_TOKEN=%s\nGITHUB_OWNER=elicia-fontain\nGITHUB_REPO=honeypot\n' "$TOKEN" > /tmp/honeypot_gh.env

scp -i "$SSH_KEY" /tmp/honeypot_gh.env "$REMOTE:/tmp/honeypot_gh.env" >/dev/null
rm -f /tmp/honeypot_gh.env

REMOTE_SCRIPT=$(cat <<'REMOTE'
ENV=/opt/honeypot/honeypot.env
if ! grep -q "^GITHUB_TOKEN=" "$ENV"; then
  cat /tmp/honeypot_gh.env >> "$ENV"
fi
rm -f /tmp/honeypot_gh.env
chown honeypot:honeypot "$ENV"
chmod 600 "$ENV"
systemctl restart honeypot
REMOTE
)
ENCODED=$(printf '%s' "$REMOTE_SCRIPT" | base64 | tr -d '\n')
printf '%s\n' "$HONEYPOT_SUDO_PASS" |
  ssh -i "$SSH_KEY" "$REMOTE" "sudo -S -p '' sh -c 'echo $ENCODED | base64 -d | sh'" 2>&1 | tail -2

printf '%s\n' "$HONEYPOT_SUDO_PASS" |
  ssh -i "$SSH_KEY" "$REMOTE" "sudo -S -p '' grep -c '^GITHUB_' $ENV" 2>&1 | tail -1
