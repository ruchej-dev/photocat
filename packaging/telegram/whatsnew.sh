#!/usr/bin/env bash
# The brief "what's new" of a release, for the Telegram post (M38.1).
#
#   packaging/telegram/whatsnew.sh CHANGELOG.ru.md 0.2.0 [MAX] [PER_GROUP]
#
# Prints at most MAX bullets (8 by default, at most PER_GROUP of them from one `###` group) of the
# `## [X.Y.Z]` section of the changelog: each bullet joined to one line, without its milestone tag,
# with Markdown marks dropped and cut at the first colon or dash inside the first 240 bytes — the part
# before it is the statement — or, when there is none, to 200 bytes at a word boundary. A channel post is a post,
# not the journal: the rest of the story is one link away.
#
# `LC_ALL=C` is on purpose: the runner's `awk` is mawk and this machine's is gawk, and only the C
# locale makes both count bytes. A cut at a space is safe in UTF-8 — a space is one byte.
#
# Exit 1 when the changelog has no section for that version: a release with no notes is a defect,
# not a quiet empty list.
set -euo pipefail

file=${1:?usage: whatsnew.sh CHANGELOG VERSION [MAX] [PER_GROUP]}
version=${2:?usage: whatsnew.sh CHANGELOG VERSION [MAX] [PER_GROUP]}
max=${3:-8}
per_group=${4:-2}

[ -f "$file" ] || { echo "whatsnew: no $file" >&2; exit 1; }

LC_ALL=C awk -v want="$version" -v max="$max" -v per_group="$per_group" '
  # The lead of a bullet says what changed; what follows a colon or a dash explains it. A semicolon
  # is not a cut: it continues the thought and the second half often carries the verdict ("wrote
  # 746.91174 ms; now whole milliseconds"). `index` works on bytes, so the em dash is found in the C
  # locale as well.
  function clause(s,   a, b, n) {
    a = index(s, ": "); b = index(s, " — ")
    n = a
    if (b && (!n || b < n)) n = b
    return n
  }
  function cut(s,   n, p, i) {
    gsub(/`/, "", s)
    gsub(/\*\*/, "", s)
    gsub(/[ \t]+/, " ", s)
    sub(/^ /, "", s)
    gsub(/ ?\[M[0-9][^]]*\]/, "", s)
    sub(/[ ]+$/, "", s)
    n = clause(s)
    if (n >= 30 && n <= 240) {
      s = substr(s, 1, n - 1)
      sub(/[ ,.;:]+$/, "", s)
      return s
    }
    if (length(s) > 200) {
      # A comma is the place to stop when there is one: the lead stays whole, the rest is named by
      # the ellipsis.
      p = 0
      for (i = 1; i < length(s) && i < 220; i++) if (substr(s, i, 2) == ", ") p = i
      if (p < 80) {
        p = 200
        while (p > 0 && substr(s, p, 1) != " ") p--
        if (p == 0) p = 200
      }
      s = substr(s, 1, p)
      sub(/[ ,.;:]+$/, "", s)
      s = s "…"
    }
    return s
  }
  function flush() {
    if (bullet != "" && taken < max) { printf "• %s\n", cut(bullet); taken++ }
    bullet = ""
  }
  BEGIN { inside = 0; per = 0; taken = 0; bullet = "" }
  !inside && index($0, "## [" want "]") == 1 { inside = 1; next }
  inside && /^## / { flush(); exit }
  inside && /^### / { flush(); per = 0; next }
  inside && /^- / {
    flush()
    per++
    bullet = (per <= per_group) ? substr($0, 3) : ""
    next
  }
  inside && bullet != "" && /^[ \t]/ { bullet = bullet " " substr($0, 2); next }
  END { if (inside) flush() }
' "$file" | { list=$(cat); if [ -z "$list" ]; then
    echo "whatsnew: $file has no '## [$version]' section (or no bullets in it)" >&2
    exit 1
  fi; printf '%s\n' "$list"; }
