#!/usr/bin/env bash
HOST=ik1-217-78620.vs.sakura.ne.jp

echo '== headers =='
curl -sI -A 'hdr-check' "http://$HOST:8080/" | grep -iE 'x-frame|x-content|referrer|content-security|HTTP/'

echo '== rate limit: 15 req with rotating UA =='
for i in $(seq 1 15); do
  code=$(curl -s -o /dev/null -w '%{http_code}' -A "ua-$i" "http://$HOST:8080/")
  echo -n "$code "
done
echo

echo '== stats no token =='
curl -s -o /dev/null -w '%{http_code}\n' "http://$HOST:8080/stats"

echo '== slowloris: hold headers, expect close around 10s =='
start=$(date +%s)
( printf 'GET / HTTP/1.1\r\nHost: x\r\n'; sleep 15 ) | timeout 20 nc "$HOST" 8080 >/dev/null 2>&1
end=$(date +%s)
echo "closed after $((end - start))s"

echo '== admin panel still works =='
curl -s -A 'panel-check' "http://$HOST:8080/admin/panel" | grep -o '<code>[^<]*</code>' | head -1
