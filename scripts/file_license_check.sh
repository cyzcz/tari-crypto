#!/bin/bash
# run from any directory; resolves the repository root automatically
set -uo pipefail

REPO_ROOT=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd) || exit 1
cd "$REPO_ROOT" || exit 1

if [ ! -f .license.ignore ]; then
    echo "Error: .license.ignore not found in $REPO_ROOT" >&2
    exit 1
fi

TMP=$(mktemp) || exit 1
trap 'rm -f "$TMP"' EXIT

RAW=$(rg -i "Copyright.*The Tari Project" --files-without-match -g '!*.{Dockerfile,asc,bat,config,config.js,css,csv,drawio,gitkeep,hbs,html,iss,json,lock,md,min.js,ps1,py,rc,scss,sh,sql,svg,toml,txt,yml}' .)
RG_STATUS=$?
# ripgrep exits 0 when files without matches are found, 1 when all files match, and >=2 on errors.
if [ "$RG_STATUS" -gt 1 ]; then
    echo "Error: ripgrep failed with exit status $RG_STATUS" >&2
    exit 1
fi

if [ -n "$RAW" ]; then
    printf '%s\n' "$RAW" | LC_ALL=C sort >"$TMP"
else
    : >"$TMP"
fi

if ! DIFFS=$(diff -u .license.ignore "$TMP"); then
    echo "New files detected that either need copyright/license identifiers added, or they need to be added to .license.ignore"
    echo "NB: The ignore file must be sorted alphabetically!"

    echo "Diff:"
    echo "$DIFFS"
    exit 1
fi
