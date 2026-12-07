#!/usr/bin/env bash
PASS='z1yyMCrgE7nUEJVo'
TOKEN=$(echo "$PASS" | sudo -S -p '' cat /opt/honeypot/honeypot.env | grep '^HONEYPOT_STATS_TOKEN=' | cut -d= -f2)
echo "token_length=${#TOKEN}"
echo -n "with_token(local): "
curl -s -o /dev/null -w "HTTP %{http_code}\n" -H "X-Stats-Token: $TOKEN" http://localhost:3001/stats
echo -n "no_token(local): "
curl -s -o /dev/null -w "HTTP %{http_code}\n" http://localhost:3001/stats
echo -n "bearer(local): "
curl -s -o /dev/null -w "HTTP %{http_code}\n" -H "Authorization: Bearer $TOKEN" http://localhost:3001/stats
