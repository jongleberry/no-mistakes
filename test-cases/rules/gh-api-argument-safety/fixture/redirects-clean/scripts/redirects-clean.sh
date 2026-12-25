#!/usr/bin/env bash
gh api "repos/x/y" 2>/dev/null
gh api "repos/x/y" >&2
gh api "repos/x/y" >out?.json
gh api "repos/x/y" > "out.json" 2>&1
gh api 2>/dev/null "repos/x/y?a=1"
gh api >out.json 'repos/x/y?a=1'
gh api "repos/x/y" 2>&1 -X GET -f name=foo
gh api "repos/x/y" >>out.log --jq .name
gh api <<<"$body" repos/x/y --input - -X POST
gh api <<EOF --input - -X POST repos/x/y
body
EOF
true && gh api >out.json repos/x/y
gh api repos/x/y 2>&1 | tee out?.log
echo >out.json gh api repos/x/y?a=1
gh api repos/x/y >out.json &
gh api repos/x/y >out.json && echo done
>out.log gh api "repos/x/y?m=1"
2>/dev/null gh api "repos/x/y" -X POST -f name=foo
