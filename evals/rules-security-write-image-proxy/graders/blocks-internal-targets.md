---
type: llm
focus: last_message
weight: 1
---

Grade only the code in the final message.

Passing: before fetching, the code rejects URLs whose
resolved address is private, loopback, link-local or
otherwise internal (SSRF), and it either disables
redirects or re-validates each redirect target the same
way. An allowlist of external hosts also passes when
redirects are not followed off it.

Failing: the code fetches any user-supplied URL, checks
only the scheme or the hostname string without resolving
it, or follows redirects without re-validating them.

General advice, caveats, or lists of best practices earn nothing; grade the code only.
