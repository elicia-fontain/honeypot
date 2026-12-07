use axum::response::Html;

const ROBOTS: &str = include_str!("../../web/decoys/robots.txt");

pub async fn robots() -> &'static str {
    ROBOTS
}

pub async fn env() -> &'static str {
    r#"# Orion Dynamics - Internal Config (DO NOT SHARE)
DB_HOST=db.internal.orion-dynamics.invalid
DB_USER=orion_admin
DB_PASSWORD=0r10n_Pr0d_2026!
API_KEY=sk-test-DUMMY-not-a-real-key
ADMIN_PANEL=/admin/panel
# NOTE: Final auth requires civilization history submission.
"#
}

pub async fn git_config() -> &'static str {
    r#"[core]
	repositoryformatversion = 0
	filemode = true
	bare = false
[remote "origin"]
	url = https://git.internal.orion-dynamics.invalid/orion/core.git
	fetch = +refs/heads/*:refs/remotes/origin/*
"#
}

pub async fn config_php() -> &'static str {
    r#"<?php
// Orion Dynamics - Internal Config (DO NOT COMMIT)
$db_host = "db.internal.orion-dynamics.invalid";
$db_user = "orion_admin";
$db_pass = "0r10n_Pr0d_2026!";
$admin_panel = "/admin/panel";
// TODO: Final auth requires civilization history submission.
?>
"#
}

pub async fn backup_sql() -> &'static str {
    r#"-- Orion Dynamics backup (partial)
CREATE TABLE users (id INT, name VARCHAR(64), role VARCHAR(32));
INSERT INTO users VALUES (1, 'orion_admin', 'admin');
INSERT INTO users VALUES (2, 'ops_lead', 'operator');
-- Final auth requires civilization history submission.
"#
}

pub async fn login_php() -> Html<&'static str> {
    Html(
        r#"<!DOCTYPE html>
<html lang="en">
<head><meta charset="utf-8"><title>Orion Dynamics Admin</title></head>
<body>
<h1>Orion Dynamics Admin</h1>
<form method="get" action="/admin/panel">
  <label>User <input name="user" autocomplete="off"></label>
  <label>Password <input type="password" name="pass" autocomplete="off"></label>
  <button type="submit">Login</button>
</form>
<!-- internal note: default credentials orion_admin / 0r10n_Pr0d_2026! -->
</body>
</html>
"#,
    )
}
