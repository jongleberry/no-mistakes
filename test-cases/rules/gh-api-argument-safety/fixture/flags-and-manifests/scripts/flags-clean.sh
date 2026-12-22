#!/usr/bin/env bash
set -euo pipefail
# Clean twins for every field flag spelling, static and dynamic, before and after endpoint
gh api -X GET -f a=1 repos/o/r/issues
gh api -XGET -f "a=$V" repos/o/r/issues
gh api --method GET -fa=1 repos/o/r/issues
gh api --method=GET -f"a=$V" repos/o/r/issues
gh api repos/o/r/issues -f a=1 -X GET
gh api repos/o/r/issues -f "a=$V" -XGET
gh api repos/o/r/issues -fa=1 --method GET
gh api repos/o/r/issues -f"a=$V" --method=GET
gh api -X POST -F n=1 repos/o/r/issues
gh api -XPOST -F "n=$N" repos/o/r/issues
gh api --method POST -Fn=1 repos/o/r/issues
gh api --method=POST -F"n=$N" repos/o/r/issues
gh api repos/o/r/issues -F n=1 -X POST
gh api repos/o/r/issues -F "n=$N" -XPOST
gh api repos/o/r/issues -Fn=1 --method POST
gh api repos/o/r/issues -F"n=$N" --method=POST
gh api -X POST --field title=hi repos/o/r/issues
gh api -X POST --field "title=$TITLE" repos/o/r/issues
gh api --method=POST --field=title=hi repos/o/r/issues
gh api --method=POST --field="title=$TITLE" repos/o/r/issues
gh api repos/o/r/issues --field title=hi -X POST
gh api repos/o/r/issues --field "title=$TITLE" -X POST
gh api repos/o/r/issues --field=title=hi --method=POST
gh api repos/o/r/issues --field="title=$TITLE" --method=POST
gh api -X POST --raw-field body=hi repos/o/r/issues
gh api -X POST --raw-field "body=$B" repos/o/r/issues
gh api --method=POST --raw-field=body=hi repos/o/r/issues
gh api --method=POST --raw-field=body="$B" repos/o/r/issues
gh api repos/o/r/issues --raw-field body=hi -X POST
gh api repos/o/r/issues --raw-field "body=$B" -X POST
gh api repos/o/r/issues --raw-field=body=hi --method=POST
gh api repos/o/r/issues --raw-field=body="$B" --method=POST
# Non-field value flags in both spellings, static and dynamic, before and after endpoint
gh api -X=GET -F page=2 repos/o/r/issues
gh api repos/o/r/issues -X=GET -F page=2
gh api -X=GET -f=a=1 repos/o/r/issues
gh api repos/o/r/issues -F=n=1 -X=GET
gh api --jq .name repos/o/r/issues
gh api --jq "$FILTER" repos/o/r/issues
gh api --jq=.name repos/o/r/issues
gh api --jq="$FILTER" repos/o/r/issues
gh api repos/o/r/issues --jq .name
gh api repos/o/r/issues --jq "$FILTER"
gh api repos/o/r/issues --jq=.name
gh api repos/o/r/issues --jq="$FILTER"
gh api -q .name repos/o/r/issues
gh api -q.name repos/o/r/issues
gh api -q=.name repos/o/r/issues
gh api -q"$FILTER" repos/o/r/issues
gh api -q="$FILTER" repos/o/r/issues
gh api repos/o/r/issues -q .name
gh api repos/o/r/issues -q.name
gh api repos/o/r/issues -q=.name
gh api repos/o/r/issues -q="$FILTER"
gh api -t '{{.}}' repos/o/r/issues
gh api -t'{{.}}' repos/o/r/issues
gh api -t='{{.}}' repos/o/r/issues
gh api -t="$TPL" repos/o/r/issues
gh api repos/o/r/issues -t '{{.}}'
gh api repos/o/r/issues -t'{{.}}'
gh api repos/o/r/issues -t='{{.}}'
gh api repos/o/r/issues -t="$TPL"
gh api -H 'X-Test: 1' repos/o/r/issues
gh api -H'X-Test: 1' repos/o/r/issues
gh api -H='X-Test: 1' repos/o/r/issues
gh api -H="$HDR" repos/o/r/issues
gh api repos/o/r/issues -H "X-Test: 1"
gh api repos/o/r/issues -H"X-Test: $VAL"
gh api repos/o/r/issues -H='X-Test: 1'
gh api repos/o/r/issues -H="$HDR"
gh api repos/o/r/issues --header="X-Test: $VAL"
# Quoted dynamic endpoint alone and with recognized flags
gh api "$ENDPOINT"
gh api "$ENDPOINT" --jq .name
gh api "$ENDPOINT" --jq="$FILTER"
gh api --paginate "$ENDPOINT"
gh api -X GET "$ENDPOINT" -F page=2
# Multi-arg expansions, clustered flags, and non-ASCII flags with valid method
gh api -X GET repos/o/r/issues "$@"
gh api -X GET repos/o/r/issues "${args[@]}"
gh api -X GET repos/o/r/issues -iF page=2
gh api -X GET repos/o/r/issues -é
gh api -X GET repos/o/r/issues -–paginate
