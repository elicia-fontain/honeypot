# 運用メモ: SSH 囮と管理ポートの分離

## 構成（2026-12-08 以降）

| ポート | 待ち受け | 用途 |
| --- | --- | --- |
| 22 | honeypot (russh) | 外部からの SSH スキャン・認証試行を記録する囮 |
| 2222 | honeypot (russh) | 従来の囮。22 番と同じハンドラ |
| 22222 | sshd (systemd socket activation) | 管理者用 SSH。鍵認証のみ |
| 3001 | honeypot HTTP | 本編 |
| 8080 | honeypot HTTP | 擬似サービス / `/stats` |

- honeypot は `HONEYPOT_SSH_PORTS=22,2222` で両ポートを待ち受ける。
- 22 番は特権ポートのため、systemd unit に
  `AmbientCapabilities=CAP_NET_BIND_SERVICE` と
  `CapabilityBoundingSet=CAP_NET_BIND_SERVICE` が必要。
- ホスト鍵は `/var/lib/honeypot/ssh_host_ed25519_key` を共有する。
- 記録される `port` は実際に接続を受け付けた待ち受けポート
  （22 に来た接続は `port: 22`、2222 に来た接続は `port: 2222`）。

## 管理者 SSH

```bash
ssh -p 22222 ubuntu@ik1-217-78620.vs.sakura.ne.jp
```

- `/etc/systemd/system/ssh.socket.d/10-listen-22222.conf`:

```ini
[Socket]
ListenStream=
ListenStream=0.0.0.0:22222
ListenStream=[::]:22222
```

- パスワード認証は無効化済み
  （`/etc/ssh/sshd_config.d/10-no-password.conf`）。
  `PasswordAuthentication no` / `KbdInteractiveAuthentication no`。
- `ubuntu` のパスワードは残っているが、SSH では使えない。

## 切り替え手順（再実施する場合）

1. さくらのパケットフィルタで 22222 を開放する。
2. `ss -ltnp | grep 22222` で 22222 が空いていることを確認する。
   一時的な検証プロセスを残したまま `ssh.socket` を再起動すると、
   ユニットが `Result=resources` で失敗し、22 番も停止する。
3. `ssh.socket` の drop-in に 22222 を**追加**し、22 と併存させる。
   `systemctl daemon-reload && systemctl restart ssh.socket`。
4. 22222 で鍵ログインできることを確認する。
   **この確認までは 22 番を残す。**
5. drop-in を `ListenStream=` でリセットし、22222 のみにする。
   `daemon-reload` と `restart` 後、`ss` で 22 が消えたことを確認する。
6. honeypot の `HONEYPOT_SSH_PORTS` を `22,2222` にして再起動する。
7. 外部からバナーを確認する。
   - 22 / 2222: `SSH-2.0-OpenSSH_9.0p1 Ubuntu-22.04`（囮）
   - 22222: `SSH-2.0-OpenSSH_10.2p1 Ubuntu-...`（本物）
8. 管理ポートのパスワード認証を無効化し、鍵ログインを再確認する。

## 切り戻し

- 22 番を SSH に戻す場合:
  1. honeypot の `HONEYPOT_SSH_PORTS` を `2222` にして再起動する。
  2. `ssh.socket` の drop-in から `ListenStream=` リセット行と
     22222 行を外し、22 のみ（元の `0.0.0.0:22` / `[::]:22`）に戻す。
  3. `systemctl daemon-reload && systemctl restart ssh.socket`。
  4. 22 番で鍵ログインできることを確認する。
- 22222 を使い続ける限り、22 番を honeypot に譲ったままでよい。

## 監視

- 稼働確認: `systemctl status honeypot`、`ss -ltnp | grep -E ':(22|2222|22222) '`
- 記録: `/var/lib/honeypot/honeypot.db`（SQLite）
- 集計: `GET /stats` に `x-stats-token` ヘッダを付ける。
- ログ: `journalctl -u honeypot`、`journalctl -u ssh`

## 切り替え直後の実績

- 切り替え直後から 22 番に bot が到達し、`auth_none` に続いて
  `auth_password`（`root`、`sysadmin`）が記録された。
- 従来の sshd ログでは `Invalid user` のみでパスワード試行が
  観測できなかったが、囮に置き換えることで認証試行を取得できる。

## ログの見方（OpenSSH 10 以降）

- セッション単位のログは `sshd-session` プロセスから出る。
  `journalctl _COMM=sshd` では 0 件になるため、
  `journalctl _COMM=sshd-session` または `journalctl -u ssh` を使う。
- `sshd -T` の `port` は設定ファイル上の値（22）を返す。
  実際の待ち受けは `ssh.socket` の drop-in で 22222 になっており、
  `ss -ltnp` で確認する。
- sshd のログには接続先の待ち受けポート番号が含まれない。
  `grep 22222 /var/log/auth.log` で接続を抽出することはできない。
  22222 は sshd 専用なので、`sshd-session` の
  `Invalid user` / `Accepted publickey` がそのまま管理ポートの記録になる。
- パスワード認証は無効のため、`Failed password` は 0 件のまま。
  試行は `Invalid user` と `Connection closed ... [preauth]` で確認する。

## ローカル統計ダッシュボード

`/stats` のスナップショットを手元で見るための補助ツールは、
リポジトリの外（作業ディレクトリ直下の `.attack/`）に置いている。

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File .attack\status.ps1
powershell -NoProfile -ExecutionPolicy Bypass -File .attack\status.ps1 -Open
```

- 出力は `.attack/dashboard.html`。公開ページではなく、ローカル表示専用。
- トークンは `HONEYPOT_STATS_TOKEN` 環境変数、または
  `.attack/.stats_token` から読む。HTML には埋め込まない。
- `.attack/.stats_token` は `.gitignore` 対象。リポジトリに追加しない。
- 外部公開する場合は、別途認証と TLS を付ける。

## 認証情報の扱い

- sudo パスワード、GitHub トークン、stats トークンを
  スクリプトやリポジトリに直接書かない。
- サーバー側は `/opt/honeypot/honeypot.env`（`chmod 600`）に置く。
- ローカルの管理スクリプトは `HONEYPOT_SUDO_PASS` などの
  環境変数から受け取る。
- 過去のコミットに sudo パスワードが含まれていた。
  2026-12-09 にローテーション済み。新しい値はリポジトリ外で管理する。
  履歴には旧値が残るため、漏えい済みとして扱う。
