#!/usr/bin/env bash
gh api "repos/x/y" 2>/dev/null -f name=foo
gh api 2>&1 repos/x/y?a=1
gh api >out.json repos/x/y?a=1
gh api "repos/x/y" 2>&1 -f name=foo&color=bar
gh api &>out.log repos/x/y?b=1
gh api >>out.log repos/x/y?c=1
gh api >&2 repos/x/y?d=1
gh api 2>&- repos/x/y?e=1
gh api <input.json repos/x/y?f=1
gh >out.json api repos/x/y?g=1
true && gh api >out.json repos/x/y?h=1
gh api repos/x/y | gh api >out.json repos/x/y?i=1
gh api <<EOF repos/x/y?j=1
body
EOF
gh api <<EOF >out.json repos/x/y?k=1
body
EOF
gh api >out.json repos/x/y&per_page=1
env >out.json GH_HOST=example.com gh api repos/x/y?l=1
gh api repos/x/y >out.json $EXTRA
true && gh api repos/x/y&per_page=1
>out.log gh api repos/x/y?m=1
2>/dev/null gh api "repos/x/y" -f name=foo
