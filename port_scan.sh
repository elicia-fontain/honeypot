#!/usr/bin/env bash
HOST=ik1-217-78620.vs.sakura.ne.jp
for p in 22 80 443 3001 8080 2222; do
  if nc -z -w 3 "$HOST" "$p" 2>/dev/null; then
    echo "port $p: OPEN"
  else
    echo "port $p: closed/filtered"
  fi
done
