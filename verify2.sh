#!/usr/bin/env bash
HOST=ik1-217-78620.vs.sakura.ne.jp
sleep 65
echo '== stats no token (expect 404) =='
curl -s -o /dev/null -w '%{http_code}\n' "http://$HOST:8080/stats"
echo '== panel (expect sid) =='
curl -s "http://$HOST:8080/admin/panel" | grep -o '<code>[^<]*</code>' | head -1
echo '== root (expect 200) =='
curl -s -o /dev/null -w '%{http_code}\n' "http://$HOST:8080/"
