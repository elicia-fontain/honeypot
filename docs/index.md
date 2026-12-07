---
title: 年代記
---
# 年代記

ハニーポットが観測した探査と投稿の記録じゃ。

{% assign entries = site.pages | where_exp: "item", "item.path contains 'docs/'" | sort: "path" | reverse %}
{% for entry in entries %}
{% unless entry.name == "index.md" %}
- [{{ entry.name | remove: ".md" }}]({{ entry.url | relative_url }})
{% endunless %}
{% endfor %}

## 収録方針

- 本文は抜粋（先頭 200 文字）のみを公開する
- IP はソルト付きハッシュで匿名化する
- 投稿内容は年代記（クリエイティブな創作）として扱う
