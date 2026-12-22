#!/usr/bin/env bash
set -euo pipefail
# Field flags in separate and attached spellings, static and dynamic, before and after endpoint
gh api -f a=1 repos/o/r/issues
gh api -f "a=$V" repos/o/r/issues
gh api -fa=1 repos/o/r/issues
gh api -f"a=$V" repos/o/r/issues
gh api repos/o/r/issues -f a=1
gh api repos/o/r/issues -f "a=$V"
gh api repos/o/r/issues -fa=1
gh api repos/o/r/issues -f"a=$V"
gh api -F n=1 repos/o/r/issues
gh api -F "n=$N" repos/o/r/issues
gh api -Fn=1 repos/o/r/issues
gh api -F"n=$N" repos/o/r/issues
gh api repos/o/r/issues -F n=1
gh api repos/o/r/issues -F "n=$N"
gh api repos/o/r/issues -Fn=1
gh api repos/o/r/issues -F"n=$N"
gh api --field title=hi repos/o/r/issues
gh api --field "title=$TITLE" repos/o/r/issues
gh api --field=title=hi repos/o/r/issues
gh api --field="title=$TITLE" repos/o/r/issues
gh api repos/o/r/issues --field title=hi
gh api repos/o/r/issues --field "title=$TITLE"
gh api repos/o/r/issues --field=title=hi
gh api repos/o/r/issues --field="title=$TITLE"
gh api --raw-field body=hi repos/o/r/issues
gh api --raw-field "body=$B" repos/o/r/issues
gh api --raw-field=body=hi repos/o/r/issues
gh api --raw-field=body="$B" repos/o/r/issues
gh api repos/o/r/issues --raw-field body=hi
gh api repos/o/r/issues --raw-field "body=$B"
gh api repos/o/r/issues --raw-field=body=hi
gh api repos/o/r/issues --raw-field=body="$B"
gh api -f=a=1 repos/o/r/issues
gh api -f="a=$V" repos/o/r/issues
gh api repos/o/r/issues -f=a=1
gh api repos/o/r/issues -f="a=$V"
gh api -F=n=1 repos/o/r/issues
gh api -F="n=$N" repos/o/r/issues
gh api repos/o/r/issues -F=n=1
gh api repos/o/r/issues -F="n=$N"
gh api -X= -F page=2 repos/o/r/issues
gh api repos/o/r/issues -F page=2 -X=
# Dynamic method flags in separate and attached spellings, before and after endpoint
gh api -X "$METHOD" -f a=1 repos/o/r/issues
gh api -X"$METHOD" -f a=1 repos/o/r/issues
gh api -X="$METHOD" -f a=1 repos/o/r/issues
gh api --method "$METHOD" -f a=1 repos/o/r/issues
gh api --method="$METHOD" -f a=1 repos/o/r/issues
gh api repos/o/r/issues -f a=1 -X "$METHOD"
gh api repos/o/r/issues -f a=1 -X"$METHOD"
gh api repos/o/r/issues -f a=1 -X="$METHOD"
gh api repos/o/r/issues -f a=1 --method "$METHOD"
gh api repos/o/r/issues -f a=1 --method="$METHOD"
# Quoted dynamic endpoint with field flag (cannot prove not graphql)
gh api "$ENDPOINT" -F page=2
# Multi-argument expansions without explicit method
gh api repos/o/r/issues "$@"
gh api repos/o/r/issues "${args[@]}"
# Clustered flag and non-ASCII short flags without explicit method
gh api repos/o/r/issues -iF page=2
gh api repos/o/r/issues -é
gh api repos/o/r/issues -–paginate
