#!/usr/bin/env bash
gh api $ENDPOINT
gh api repos/$OWNER/issues
gh api $(echo repos/a/b/issues)
gh api --mystery repos/a/b/issues
gh api repos/a/b/issues -F page=2 -X "$METHOD"
gh api "$ENDPOINT" -F page=2
