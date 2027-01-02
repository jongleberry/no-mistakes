# lockfile diff

Show which packages changed between two lockfile versions.

## Usage

```bash
no-mistakes lockfile diff --base <ref> [--head <ref>] [--lockfile <path>] [--root <dir>] [--format json|paths]
```

## Options

| Flag | Description |
|------|-------------|
| `--base` | Base git ref to compare from (required). |
| `--head` | Head git ref (default: current working tree). |
| `--lockfile` | Path to a specific lockfile relative to `--root`. Auto-detected if omitted. |
| `--root` | Project root directory (default: current directory). |
| `--format` | Output format: `json` (default) or `paths`. |

A missing base or head revision, a revision that does not resolve to a Git
tree, or an unknown explicit lockfile path gives exit 2 and no diff. Node
`lockfileDiff` rejects the same inputs. Fetch missing history or correct the
ref and retry. A file can exist on just one side of the comparison. With
valid revisions and no detected lockfiles, an empty list is a normal result.
In a partial Git clone, `--base` prints
`note: partial Git clone; Git may download missing objects from the remote` on
stderr without changing stdout. Full clones stay silent.

## Supported lockfiles

| File | Manager |
|------|---------|
| `pnpm-lock.yaml` | pnpm, including pnpm 12 |
| `package-lock.json`, `npm-shrinkwrap.json` | npm |
| `yarn.lock` | yarn (classic and berry) |
| `bun.lock` | bun |
| `poetry.lock` | poetry |
| `uv.lock` | uv |
| `Pipfile.lock` | pipfile |
| `go.mod` | go |
| `Cargo.lock` | cargo |
| `Gemfile.lock` | gemfile |
| `composer.lock` | composer |
| `Package.resolved` | swift (v1–v3) |
| `packages.lock.json`, `packages.<variant>.lock.json` | nuget (v1–v2; variant files require `--lockfile`) |

Text `bun.lock` files can include comments and trailing commas. Yarn (Berry and
classic) and Bun classify `workspace:`, `root:`, `portal:`, `link:`, `file:`,
`git` / `github:` / `gitlab:` / `bitbucket:` / `ssh:`, and tarball URLs into
their matching resolution kinds (unwrapping Yarn Berry `virtual:` and `patch:`
wrappers). Bun also validates `overrides` as a JSON object and reads
non-root `workspaces` entries (enriching `workspace:` package versions and
reporting unreferenced workspace members). SwiftPM `Package.resolved` pins
(versions 1–3) classify `registry` pins as registry and `remoteSourceControl`
pins as git, hashing location, revision, branch, and checksum into the
fingerprint. NuGet `packages.lock.json` (versions 1–2) uses `<framework>:<name>`
identities, classifies `Project` entries as workspace and package entries as
registry, and canonicalizes each entry object with sorted keys so reordering
does not report a change.
Auto-detection ignores `bun.lockb`. `--lockfile bun.lockb` warns that the
binary lockfile cannot be parsed, omits it, and still exits 0. In Node,
`lockfileDiff({ base, lockfile: "bun.lockb", includeWarnings: true })` returns
an empty `entries` array and a warning with `code: "binary-lockfile"`,
`lockfile`, and `message`. Without `includeWarnings`, the Node promise rejects
for explicit binary lockfiles and returns an array for supported lockfiles.

`poetry.lock`, `uv.lock`, and `Cargo.lock` are parsed as TOML. Poetry package versions must follow PEP 440 and retain their original spelling. Each
`[[package]]` table contributes one package: name, version, and a fingerprint.
A `[package.dependencies]` table stays on that package. Cargo `registry+` and
`sparse+` sources are registry and use `checksum`, including legacy
checksums recorded in `[metadata]`. `git+` is git and uses
`checksum` or the source string. A git query is percent-decoded once, so an
encoded branch matches the plain branch. A package version is `major.minor.patch`
with an optional prerelease and build. `path+` is a directory. A package with no
source is the workspace. Cargo also reads legacy `[root]` records. Poetry git uses `resolved_reference`, then
`reference`. A Git subdirectory selector contributes to that fingerprint.
Other Poetry packages use sorted file hashes, including legacy
`[metadata.files]` and `[metadata.hashes]` representations. For a local file
dependency, the legacy file list contributes only the matching archive hash. A Poetry directory uses its source path as the fingerprint.
Poetry `url` and `file` sources are tarballs. A tarball with no file hashes uses its source URL.
uv requires a top-level `version` marker. A package name cannot contain spaces. A present version must be PEP 440, including an empty version, an implicit pre-release numeral, the pre spelling, and a hyphenated post-release. uv git uses the commit in the URL fragment after `#`, then `rev`, and
includes the Git subdirectory selector. A git source with neither pin is malformed. uv
`editable`, `directory`, and `virtual` sources use the directory path as
their fingerprint and may omit `version`. uv combines sorted wheel and
source-distribution hashes. Direct URLs and local archives
are tarballs. A direct URL subdirectory selector contributes to its
fingerprint. `Pipfile.lock` reads `default`,
`develop`, and custom package categories. The object key is the name. A leading `==` is
removed from `version`. A git or path entry may omit `version`; its
fingerprint is `ref` or `path`. A Git subdirectory selector contributes to
that fingerprint. File, URL, and other version-control sources
may omit `version`. Their source URL, non-Git revision, and subdirectory
selector contribute to the fingerprint. A registry entry
requires `version` and uses all sorted hashes. `go.mod` requires exactly one
module declaration and reads `require` lines, including `// indirect` and revision
names written in place of canonical versions. Double-quoted requirement paths are accepted, and a backtick-quoted requirement is malformed. An empty `require ()` block
contributes no packages.
`replace`, `exclude`, `retract`, and `go.sum`
are not packages. `Gemfile.lock` reads specs indented four spaces. A package-shaped line at another indent is malformed, and deeper
lines are dependencies. An unrecognized line at column zero ends the current section. A package version must start with a number and may include a prerelease or platform suffix. A `GIT` revision contributes to its fingerprint along with any `glob`
selector and enabled submodules. A matching `CHECKSUMS` entry supplies its fingerprint. A lone `sha256`
digest stays bare. Hexadecimal, base64 and URL-safe base64 sha256 values are stored as lowercase hex, and any other algorithm-tagged list is stored as sorted `algo=digest` pairs. A `PATH` entry uses its `remote` value and any `glob` selector as the
directory fingerprint. `PLUGIN SOURCE` specs use the plugin remote as their
fingerprint. `composer.lock` reads `packages` and `packages-dev`. A present `dist` or `source` object requires `type` and `url`. A `source` object also requires a string `reference`. A null development section contributes no packages.
Distribution references take precedence over checksums. An unpinned archive
without a checksum uses its distribution URL. A path source
uses its directory URL and any reference, and a git source with no dist is git.

`lockfile diff` warns and omits unreadable files and malformations in
checked formats (including `Package.resolved` and `packages.lock.json`) from
either revision. A zero-byte file in a checked format is malformed. A missing
file contributes an empty package list for that revision. The async
`lockfileDiff()` call rejects with the same description. `pom.xml`, Gradle
lockfiles, `mix.lock`, and `pubspec.yaml` are not lockfile diffs.

pnpm 12 still writes `lockfileVersion: '9.0'`. When the project pins pnpm 12, or has config dependencies, `pnpm-lock.yaml` is two YAML documents. The env document comes first and records `configDependencies` and `packageManagerDependencies`. The project document is last. Package diffs union `packages` from every document, so a pnpm pin or config dependency change is reported. Importer and snapshot impact use the project document. A document before that project document must be an env lockfile: its `.` importer has only `configDependencies` and `packageManagerDependencies`. Anything else is rejected instead of being read as the workspace. A `resolution.revision` field is accepted metadata; the `integrity` digest remains the package identity. Lockfile majors outside 5 through 9 stay unsupported.

Without an explicit path or `--head`, detection includes visible worktree lockfiles
and lockfiles tracked at the base revision that are now absent. A staged or
committed deletion reports the base packages as removed.

With `--head` and no explicit path, detection checks both Git revisions for
each supported lockfile. An undecodable file at either revision produces
a CLI warning and omission or a Node error naming that file and revision.

## Output (json format)

Returns an array of objects, one per detected lockfile:

```json
[
  {
    "lockfile": "pnpm-lock.yaml",
    "manager": "pnpm",
    "added": ["new-package"],
    "removed": ["old-package"],
    "changed": ["lodash"]
  }
]
```

## Output (paths format)

Prints one package name per line (added + removed + changed).

## Integration with `tests plan`

When `tests plan` detects a changed npm-family lockfile and `--base` is
provided, it automatically
uses this diff logic to identify impacted packages and traces them to affected tests
via `EdgeKind::PackageDependency` edges (from `package.json` → module node).

Without `--base`, providing an npm-family lockfile as `--changed-file`
with `--global-config-fallback=true`
triggers a full test suite run with a `lockfile-no-baseline` warning. The plan
also reports `incomplete: [{ kind: "dependency-baseline-missing", files }]`.
That marker is present even when global fallback is off, so a scoped
`fallback_triggered` is not complete dependency coverage. Pass
`--base <pre-change revision>` to compare the lockfile.

## Examples

```bash
# Show what packages changed in pnpm-lock.yaml since main
no-mistakes lockfile diff --base main

# Show changed package names only (for shell scripts)
no-mistakes lockfile diff --base main --format paths

# Specific lockfile in a monorepo
no-mistakes lockfile diff --base main --root packages/api --lockfile pnpm-lock.yaml

# Plan tests impacted by lockfile changes
no-mistakes tests plan --base main --changed-file pnpm-lock.yaml
```
