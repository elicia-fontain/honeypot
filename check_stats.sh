#!/usr/bin/env bash
set -euo pipefail

ENV_FILE=${HONEYPOT_ENV_FILE:-/opt/honeypot/honeypot.env}
URL=${HONEYPOT_STATS_URL:-http://localhost:8080/stats}

if [[ -n ${HONEYPOT_STATS_TOKEN:-} ]]; then
  TOKEN=$HONEYPOT_STATS_TOKEN
elif [[ -r "$ENV_FILE" ]]; then
  TOKEN=$(grep '^HONEYPOT_STATS_TOKEN=' "$ENV_FILE" | cut -d= -f2- || true)
elif sudo -n true 2>/dev/null; then
  TOKEN=$(sudo -n grep '^HONEYPOT_STATS_TOKEN=' "$ENV_FILE" | cut -d= -f2- || true)
else
  echo "Set HONEYPOT_STATS_TOKEN, or run 'sudo -v' first." >&2
  exit 1
fi

if [[ -z ${TOKEN:-} ]]; then
  echo "HONEYPOT_STATS_TOKEN is not available." >&2
  exit 1
fi

echo "token_length=${#TOKEN}"
echo -n "with_token(local): "
curl -s -o /dev/null -w "HTTP %{http_code}\n" -H "X-Stats-Token: $TOKEN" "$URL"
echo -n "no_token(local): "
curl -s -o /dev/null -w "HTTP %{http_code}\n" "$URL"
echo -n "bearer(local): "
curl -s -o /dev/null -w "HTTP %{http_code}\n" -H "Authorization: Bearer $TOKEN" "$URL"
