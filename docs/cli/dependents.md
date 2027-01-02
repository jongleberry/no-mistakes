# `no-mistakes dependents`

In configured Rust packages, a SQL file embedded by
`include_str!("../queries/read.sql")` has a direct dependency from the Rust
source that names it. The same applies to `include_bytes!`. A glob such as
`use super::*;` keeps that link. A local macro or an explicit import that
shadows the built-in removes it. For `concat!` with `CARGO_MANIFEST_DIR`,
a suffix like `/queries/read.sql` starts inside the package. A suffix like
`-data/read.sql` extends the directory name, so the graph omits that link.
Cargo test plans can also select tests whose computed paths leave the reader uncertain.

A `playwright-navigation-limit` diagnostic names a spec whose navigation
analysis reached 4,096 distinct functions. It may depend on additional
routes. The report includes only the route edges the analysis found.

Ordinary traversal follows the selected TypeScript `moduleSuffixes`.
If `./Button` resolves to `Button.ios.tsx`, the import does not appear under
`Button.tsx` merely because a test runner might load that file. Test plans
can therefore select tests even when this traversal returns no files.

A root still listed in the Git index or `HEAD` but absent from the working
tree gets a `missing-traversal-root` diagnostic. This can happen after a
deletion, a staged rename or a sparse checkout. Only resolved edges count,
so an empty `files` list cannot rule out consumers of the missing file.

An unfinished TypeScript or JavaScript edit can hide a dependency even in
a query limited to workspace links, route imports, or React renders. The
ordinary import graph keeps recovered imports. Route-import traversal skips
files with syntax errors, even when the parser recovered an import. A
`source-parse-error` diagnostic names the affected file when the selected
relationships rely on its source.

An `incomplete-checkout` diagnostic counts missing tracked JavaScript and
TypeScript files that could import the queried source or an asset such as
JSON or CSS. This includes queries restricted to workspace or route imports.
For direct readers, `--test` checks missing paths against runner patterns
even when other tests are present. If a runner config is missing, the count
includes the config itself. Tests identifiable only by its custom patterns
may be absent from the count. An empty result with this diagnostic cannot
rule out consumers.

For Python and Rust roots, language dependency queries also count missing
tracked sources of the same language in configured packages. An omitted
module can hide both direct readers and readers reached through that module.

The count omits files under built-in exclusions such as `fixtures/` and
build output, even with `filesystem.followBuildOutput` enabled. A missing
importer there may have been reachable through another import. Counting
every file in those directories would also flag unrelated sparse paths.

For Go and Rust, an `omitted-server-route` diagnostic names the file and
line of an unresolved registration. For example, a computed group prefix
in `app.go` can hide clients of a handler in `routes.go`. The warning adds
no dependency edge.

When a Fastify prefix is unknown, `omitted-server-route` identifies the
registration that prevented matching callers to a handler. An empty result
then cannot rule out clients of that handler.

When a computed module path could change the answer, the traversal is partial.
The `computed-import` diagnostic names the caller. The file list includes only
known edges, so an empty list with this warning cannot rule out a dependency.

In Rust, a cycle of type aliases without a concrete declaration cannot prove
which file owns an associated function. The query reports the possible caller
as `unplaced-rust-name`. A computed `include!` can also bring a receiver call
into another package, so that package's methods may still have callers.

Reverse traversal reveals the files, tests and modules that can be affected by
an edit. A transitive consumer may be affected even without a direct import.
File entries carry `roles` (`compiler`, `runtime`, or both) alongside `via` to
distinguish TypeScript compiler edges from runtime edges.
For symbol queries through a chain of re-exports, each dependent shows the
roles of its own connection to the preceding module. Roles apply to the
whole file pair. A separate value import, re-export, `require()` or dynamic
`import()` of the same module can add `runtime` even when the queried symbol
is a type.

File entries in JSON and YAML also carry `uncertain: true` when every shortest
path to that file crosses an uncertain TypeScript client route or HTTP match
(omitted when false; non-TypeScript clients are not marked uncertain).

[Usage reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/cli/dependents.md)

A query for one symbol answers a narrower question: who may use this export?
It follows the symbol through barrels, namespace imports, `import()` and `import.meta.glob`, and
leaves out files that take only other names. When it cannot tell which names a
file reads, it keeps the file, because a missing consumer costs more than an
extra one. `symbols --mode signature-impact` and symbol test plans use the same
reads, but their answers can differ. For `export * as ns`, `dependents` keeps
every file that imports `ns`, while signature impact lists only the files that
read the symbol through it. A test plan reads the members too, and takes every
export only where `ns` is used whole, as in `const { price } = ns`. Naming `ns`
to export it again, or to reach one member, is no such use. A plan can also
select a test that takes another name from the same barrel, or from a file in
which something else reads the symbol. It can miss what a file with exports of
its own uses only inside a callback, as in `handlers.push(() => price(1))`.

A Markdown page that is locked, gone or broken cannot show its links, and any of
them could lead to the queried file. The report names such a page, so that a
short list is not taken for a complete one.

Workspace imports use the importing project's TypeScript `customConditions` when
its effective module resolution mode is `bundler`, `Node16`, or `NodeNext`
(including TypeScript 6 defaults when `moduleResolution` is omitted).
An export with a Bun branch can therefore have different dependents from
its default branch. Package key order determines the first matching branch.
Conditions inherited through `extends` are replaced by a child array or cleared
with `null` or `[]`. A malformed `customConditions` value counts as unset while
the rest of the config still applies. Legacy modes such as `node10` and
`classic` ignore them.

A source that is not UTF-8 keeps its edges when its own compiler accepts it, for
example a Latin-1 Java or PHP file. A file that cannot be read is named in the
report, so its missing dependents are not mistaken for an unused target.

Changes to tracked JSON modules in a `fixtures` folder reach their importing
files. Nested TypeScript callers use their own covering configuration.

In configured Python packages and Go modules, a symbol root such as
`helpers/picking.py#pack` follows references to that declaration. A file
importing only another function from the same module is excluded. Go uses
package-local names and every binding of each import path, including a
default package name used alongside an alias. When
a receiver method and a package function share a name in one file, either
can keep the name live. A key in a named literal can be a map key or a
struct field. Symbol queries include possible same-package key references
even for unexported names. These candidates add no file-level edges.

Python re-exports count as direct uses. Transitive results include all
importers of the re-exporting file, even those that import only another name.
For a method root such as `cart.py#Cart.total`, a receiver call counts when
the receiver's class is written as a parameter annotation, a constructor call,
or `self` in the queried class or a subclass, and the method resolved through
that receiver belongs to the queried owner. An overriding subclass's `self.total()`
therefore does not count as a use of `Cart.total`. A call to the same method
name whose receiver class or resolved method owner cannot be proven adds no
dependent. It is reported as `unproven-python-receiver` with the call's file
and line, so an empty or short list is not read as exhaustive.

<!-- cspell:ignore getattr getattribute -->

A known subclass can change which method runs for `self` or an annotated
parameter, even when the method is inherited. Known ancestry still counts
when another base cannot be read. If an override or an unread mixin could
change dispatch, the call is unproven. A missing method is also unproven
when `__getattr__` or `__getattribute__` could supply it. Methods defined
under `if` or `try` can be queried, but their dispatch remains uncertain.

In `item: Base = Child()`, the constructor determines the receiver. A
constructor default on a parameter leaves the receiver unproven because
the caller can supply another value.

<!-- cspell:ignore unconfigured -->

### Files outside language configuration

An empty result cannot establish that a file has no users when the graph
does not cover its language or directory. For languages enabled by package,
module or app lists, `unconfigured-language` identifies the missing setting.
Dependency queries report this diagnostic when the requested relationships
use language configuration. Test plans and
impacted checks include it in their warnings. A root Cargo manifest alone
does not guarantee that the current command runs Rust test discovery.
