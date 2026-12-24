#!/usr/bin/env bash
cat <<TEXT
Don't run this by hand.
TEXT
echo Don\'t
gh api repos/a/b/issues?page=4 # no-mistakes-disable-line gh-api-argument-safety: reviewed
echo done # no-mistakes-disable-line gh-api-argument-safety: no longer needed
