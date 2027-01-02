#[path = "types_edges_domain.rs"]
mod domain;
#[path = "types_edges_sort.rs"]
mod sort;

/// The kind of dependency edge connecting two nodes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum EdgeKind {
    /// Statically resolved lexical function invocation. Opt-in.
    Call,
    /// Explicit configured producer dispatch to an assertion owner. Opt-in.
    AssertionOwner,
    /// Statically resolved class `extends` relationship: derived -> base. Opt-in.
    Extends,
    /// Regular TS/JS static import.
    Import,
    /// Opt-in syntactic named/default import consumer.
    SymbolImport,
    /// Opt-in re-export alias or concrete star relay.
    SymbolReexport,
    /// Opt-in import whose symbol selector cannot be established.
    SymbolImportUnknown,
    /// Opt-in type-only named/default import consumer (never a runtime use).
    SymbolTypeImport,
    /// Opt-in type-only re-export alias or star relay.
    SymbolTypeReexport,
    /// Type-only import (`import type ...`).
    TypeImport,
    /// Runtime dynamic import (`import("...")`).
    DynamicImport,
    /// Lazy glob candidate or string-literal `import("...")` inside a function the static call graph
    /// does not prove executes (for example a JSX `onClick` loader).
    ConditionalDynamicImport,
    /// Conservative runtime import used for Playwright route reachability.
    RouteImport,
    /// CommonJS `require("...")` call.
    Require,
    /// Literal `require("...")` in a function the static call graph does not prove executes.
    ConditionalRequire,
    /// CommonJS `require.resolve("...")` lookup, which resolves but does not load a module.
    RequireResolve,
    /// Test correspondence: `foo.mts` ↔ `foo.test.mts`.
    TestOf,
    /// Frontend/backend route reference: ref_file → route_def_file.
    RouteRef,
    /// Enqueue site → QueueJob virtual node.
    QueueEnqueue,
    /// QueueJob virtual node → worker/processor file.
    QueueWorker,
    /// Playwright spec → visited page and the Next config whose rule routed it.
    /// Registered integration sources link only to their declared pages.
    RouteTest,
    /// Next.js App Router page → inherited layout/template/error file.
    Layout,
    /// Markdown link: `*.md` → linked file.
    MarkdownLink,
    /// Cross-workspace package import (via npm workspace resolution).
    WorkspaceImport,
    /// Type-only cross-workspace package import.
    WorkspaceTypeImport,
    /// Emitted JS file -> TS/JS source file (via tsconfig rootDir/outDir).
    EmittedOutput,
    /// Dependency declared in a package.json dependency field.
    PackageDependency,
    /// CI workflow invokes a binary: `*.yml` → `src/bin/*.rs`.
    CiInvocation,
    /// HTTP call from a client file to a backend route-definition file.
    HttpCall,
    /// Process spawn: a file launches another file via `spawn`/`exec`/playwright webServer.
    ProcessSpawn,
    /// A guessed launch: a command names this file under a folder that cannot
    /// be read. Only test planning adds it; `dependencies` and `dependents` never
    /// show it.
    UnreadableLaunch,
    /// Explicit relative import of a non-code asset such as CSS, JSON, image, or wasm.
    AssetImport,
    /// File that TS/JS reads or globs, or names with a literal `new URL("./x", import.meta.url)`.
    Resource,
    /// Declared generated output file → generator input file.
    GeneratedSource,
    /// Importer of a replaced file → file an Angular `fileReplacements` entry substitutes for it.
    /// Keeps the original import edge; the build that declares the entry is kept beside the edge.
    AngularFileReplacement,
    /// React component render relationship: parent component file → rendered child component file.
    ReactRender,
    /// Playwright selector coverage: test file → app/component file matched by selector analysis.
    Selector,
    /// Swift module import from one Swift file to local files in the imported target.
    SwiftImport,
    /// Swift symbol/member reference from one Swift file to the declaring file.
    SwiftReference,
    /// SwiftPM target dependency fallback edge between package targets.
    SwiftPackageDependency,
    /// C# using directive from one file to local files in the used namespace.
    DotnetUsing,
    /// C# type/member reference from one file to the declaring file.
    DotnetReference,
    /// .NET ProjectReference fallback edge between project source files.
    DotnetProjectDependency,
    /// Terraform/OpenTofu resource reference.
    TerraformReference,
    /// Terraform/OpenTofu local module block reference.
    TerraformModuleRef,
    /// Terraform/OpenTofu output consumption reference.
    TerraformOutputRef,
    PythonImport,
    PythonReference,
    GoImport,
    GoReference,
    GoImplements,
    RustUse,
    RustMod,
    RustReexport,
    RustPackage,
    RubyRequire,
    RubyReference,
    PhpUse,
    PhpReference,
    PhpPackage,
    JavaImport,
    JavaReference,
    KotlinImport,
    KotlinReference,
    ElixirImport,
    ElixirReference,
    DartImport,
    DartReference,
    /// Workflow file → virtual job node.
    WorkflowJob,
    /// Virtual workflow job → virtual workflow step node.
    WorkflowStep,
    /// A `needs:` dependency between virtual workflow jobs.
    WorkflowNeeds,
    /// A local reusable workflow or action invoked by a job or step.
    WorkflowUses,
    /// A workflow step invokes a tracked code or package-script target.
    WorkflowRun,
    /// An upload-artifact step produces an artifact consumed by a download step.
    WorkflowArtifact,
    /// Vitest test -> setup module (so reverse impact reaches owning tests).
    VitestSetup(VitestSetupField),
    /// Playwright spec → tests in a statically named prerequisite project.
    PlaywrightProjectDependency,
    /// Caller file → virtual tRPC procedure node.
    TrpcCall,
    /// Virtual tRPC procedure node → router file that declared it.
    TrpcProcedure,
}

include!("types_vitest_setup_field.rs");
include!("types_edges_symbol.rs");

impl EdgeKind {
    fn as_core_str(&self) -> Option<&'static str> {
        match self {
            Self::Call => Some("call"),
            Self::AssertionOwner => Some("assertion-owner"),
            Self::Extends => Some("extends"),
            Self::Import => Some("import"),
            Self::TypeImport => Some("type-import"),
            Self::DynamicImport => Some("dynamic-import"),
            Self::ConditionalDynamicImport => Some("conditional-dynamic-import"),
            Self::RouteImport => Some("route-import"),
            Self::Require => Some("require"),
            Self::ConditionalRequire => Some("conditional-require"),
            Self::RequireResolve => Some("require-resolve"),
            Self::TestOf => Some("test"),
            Self::RouteRef => Some("route"),
            Self::QueueEnqueue => Some("queue-enqueue"),
            Self::QueueWorker => Some("queue-worker"),
            Self::RouteTest => Some("route-test"),
            Self::Layout => Some("layout"),
            Self::MarkdownLink => Some("md"),
            Self::WorkspaceImport => Some("workspace"),
            Self::WorkspaceTypeImport => Some("workspace-type-import"),
            Self::EmittedOutput => Some("emitted-output"),
            Self::PackageDependency => Some("package"),
            Self::CiInvocation => Some("ci"),
            Self::VitestSetup(_) => Some("vitest-setup"),
            Self::PlaywrightProjectDependency => Some("playwright-project-dependency"),
            _ => None,
        }
    }

    fn as_domain_str(&self) -> &'static str {
        domain::as_str(self)
    }

    /// Optional stable provenance for a field-specific relationship.
    pub const fn detail(self) -> Option<&'static str> {
        match self {
            Self::VitestSetup(field) => Some(field.as_str()),
            _ => None,
        }
    }

    /// Deterministic key for adjacency and traversal output. Parameterized
    /// edge kinds cannot use enum-discriminant casts for sorting.
    pub const fn sort_key(self) -> (u8, u8) {
        sort::key(self)
    }
}
