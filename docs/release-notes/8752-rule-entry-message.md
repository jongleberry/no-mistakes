---
section: breaking
---

### A rule entry's message is shown before the rule's own text

`message` on a `rules` entry now works for every rule. Most rules ignored it,
and some showed it instead of their own text. Now it comes first and the
rule's text follows, so a file name or a "could not check" reason is no longer
lost. Update tools that compare the complete text of a finding. Findings from
the same rule that previously collapsed into one finding when a replacing
`message` made their text identical now stay distinct, so finding counts and
baselines can grow.

A `message` that could never be shown now stops the run with exit 2. Remove
the `message` from these entries:

- `route-consistency`, `queue-dashboard-reachability`,
  `http-route-static-paths` and `http-call-static-paths` entries report no
  findings.
- `assert-no-fetch` findings come from `reactTraits.assertNoFetch`, not from
  the entry.

Baselines in the current format keep matching. In a baseline in the older
format, an entry whose `message` used to replace the text can show as new and
stale. Review it, then run the same check with `--write-baseline`. Older list-format
`test-correspondence` `baselineFile` rows compare the full finding text, so a
row written when `message` replaced the text becomes stale beside the prefixed
finding; update that row's text in `baselineFile` or migrate it to the current
format after review.
