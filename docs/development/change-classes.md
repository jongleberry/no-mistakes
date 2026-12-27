<!-- cspell:ignore mktemp -->

# Change classes

Every pull request belongs to one class. Reviewers state the class at the top
of a review, with the `file:line` that puts a change in the breaking or
architectural class. The class decides who may merge it.

| Class | Who merges |
| --- | --- |
| Breaking | A maintainer, after discussion |
| Architectural | A maintainer, after discussion |
| Maintenance | An orchestrator with merge authority, after review |
| None (an ordinary fix or additive feature) | An orchestrator with merge authority, after review |

## Breaking

The public APIs are the CLI and N-API, including its `.d.ts` types. Workspace
Rust crates are internal and pin one another to exact `=` versions. They are
published solely to support publishing `no-mistakes`. External struct literals
for internal Rust facts fall outside the public API contract, so adding fields
to those facts is outside the Breaking class.

A change that can break an existing caller or change documented output without
the caller changing its own configuration:

- Removing or renaming a CLI command, flag, or JSON report field.
- Removing or renaming an N-API export or an exported `.d.ts` type.
- Changing an exit code.
- New findings from a rule that is on by default.
- Broadening an opt-in rule's default behavior to reject previously documented
  valid patterns without a new option.

Additive options, new opt-in rules, and new report fields are not breaking, as
long as existing fields keep their meaning (see
[Prepared analysis ownership](../../AGENTS.md#prepared-analysis-ownership)). A
correctness fix that adds true-positive findings to an opt-in rule — even for
repositories that already configure that rule — is an ordinary fix (`None`), not
breaking, provided it stays within the rule's documented scope and keeps options
and report fields unchanged. Consumer validation still applies before the
release that ships it (see [Release](#release)).

## Architectural

A change to how the analyzer is built rather than what it reports:

- A new dependency on a remote service, another repository, or version-control
  history.
- Persisted state or caches (see [why](../why.md)).
- A new shape for the shared analysis session, canonical graph, or resolver.
- A new top-level command family.

## Maintenance

CI-only, test-only, docs-only, or dependency-only changes with no change to
analyzer behavior.

## Merge

The no-mistakes orchestrator may merge a maintenance or ordinary pull request
when both of these hold:

- The code-reviewer bot approved the exact head commit. Merge with
  `--match-head-commit` set to that commit.
- The required checks, `Tests with coverage` and `AST analysis`, are green.

Consumer validation does not gate a merge. Never merge with `--admin`. Stacked
pull requests are merged by a maintainer.

## Release

For `eslint`, confirm the plugin consumer checks passed on the selected
commit and the npm trusted publisher still names `release.yml`. Select the
bump for the plugin alone. Verify the tagged plan, npm version and release
notes, including the tested CLI version. See [release stages](release.md)
for recovery.

The orchestrator validates each `rust` release before publishing it.

1. Build a pre-release candidate from a `main` commit whose required checks
   passed, and a control binary from the last release tag.
2. Each of the two downstream consumer repositories runs both binaries against
   its own code. Both validators run every candidate. For a feature request,
   the requester's acceptance criteria are the bar.
3. If either validator rejects the candidate, fix forward or revert, then build
   a new candidate.
4. Dispatch `release.yml` only while `main` is still at the commit both
   validators approved, and only after a maintainer confirms the npm
   trusted-publishing setup is current. A normal run builds from `main` and
   publishes its own version commit on top, so if `main` has moved, build a new
   candidate instead of dispatching.
5. After the run, check that the published version commit's parent is the
   approved commit and that it changes only version numbers. A
   `resume_version` run creates no commit and republishes the commit its
   `v<version>` tag already points to. Before dispatching a resume, confirm
   that both validators approved that tagged commit, not only the current
   `main`; if they did not, release a new version instead. See
   [release stages](release.md) for when to resume.
6. Write the release text from the "Release note" sections of the merged pull
   requests ([the form](../../CONTRIBUTING.md#release-notes)). The command needs
   a signed-in `gh`. Before the tag exists, add `--until <commit>`.

   ```sh
   git fetch origin --tags
   notes="$(mktemp -d)"
   node .github/scripts/release-notes.mts <previous version> <version> "$notes/release-notes.md"
   gh release view v<version> --json body --jq .body > "$notes/intro.md"
   ```

   If it names pull requests, edit their descriptions and run the script again.
   For each revert in the range, take the reverted pull request's entry out of
   the notes.
   Keep the independent version notice from the initial release body.
   Write `$notes/body.md` with a summary, breaking changes and full notes. Publish
   it with `gh release edit v<version> --notes-file "$notes/body.md"`. GitHub
   refuses a release text over 125,000 characters. When the text would be
   longer, attach the notes instead, with
   `gh release upload v<version> "$notes/release-notes.md"` (add `--clobber`
   for a second upload), and put a link to
   `https://github.com/jongleberry/no-mistakes/releases/download/v<version>/release-notes.md`
   where the full notes would be. The script prints the size of the notes and
   says when they alone are over the limit.

Changes to `release.yml`, signing, npm provenance, or publish tokens need a
maintainer. See [release stages](release.md) for what the workflow does.

