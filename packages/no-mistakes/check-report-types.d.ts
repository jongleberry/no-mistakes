import type { CheckBaselineReport } from "./check-baseline-types";
import type { PostgresRawSqlTag } from "./postgres-raw-sql-tag-types";
import type { PostgresSqlIdentifierAssertion } from "./postgres-sql-identifier-assertion-types";
import type { QueueCheckFinding } from "./queue-report-types";
import type { ReactViolation } from "./react-report-types";
import type { Effort } from "./traversal-types";

/** A low-effort rule that used maximum analysis because a required partner was unavailable. */
export interface AnalysisFallback {
  /** Canonical rule identifier. */
  rule: string;
  /** Required partner check that could not be validated in scope. */
  partner: string;
  requested: Effort;
  effective: Effort;
}

/** A wall-clock timing. Parallel entries overlap and must not be added. */
export interface CheckTiming {
  label: string;
  durationMs: number;
  parallel: boolean;
}

/** A requested check consumer that could not finish. */
export interface CheckFailure {
  /** Identifier of the requested rule, configured trait, or check domain. */
  consumer: string;
  /**
   * Location of the failed input. For playwright-test-flow syntax errors,
   * specs under the check root use a path relative to it. Specs in an external
   * `testDir` use a normalized absolute path. Both include parser details in `message`.
   */
  file?: string;
  property?: string;
  message: string;
}

/**
 * A reviewed per-statement row limit that suppressed `postgres-bounded-statements`
 * findings for one statement. `line` is the declaration comment.
 */
export interface AcceptedStatementBound {
  rule: string;
  file: string;
  line: number;
  /** Declared maximum rows, from `rows<=N`. */
  rows: number;
  justification: string;
}

/** A SQL-looking member `.query` call whose receiver lacks executor proof. */
export interface UnprovenMemberQuerySite {
  /** Slash-separated path relative to the check root. */
  file: string;
  /** One-based line where the call starts. */
  line: number;
  /** Source text of the receiver expression. */
  receiver: string;
  /** Missing link in the declared receiver type, when available. */
  reason?: string;
}

/** Why a configured rule was skipped by check selectors. */
export type SkippedRuleReason =
  | "matched-skip"
  | "excluded-by-only"
  | "requires-full-check"
  | "outside-file-selection";

/** A configured rule skipped by rule or file selection. */
export interface SkippedRule {
  /** Canonical rule ID of the skipped rule. */
  rule: string;
  /** Reason for omitting this rule or application. */
  reason: SkippedRuleReason;
  /** Rule selector or explanation of the file restriction. */
  selector: string;
  /** One-based position among applications of this rule, when reported individually. */
  applicationIndex?: number;
}

/** A bundled rules skill that covers some findings in a report. */
export interface SkillPointer {
  /** Skill name; `no-mistakes skill <name>` prints its text. */
  name: string;
  /** Rule IDs of this report's `rules` and `advisories` findings the skill covers, sorted. */
  rules: string[];
}

export interface CheckReport {
  /** Present and true only for a named-file check, even when no rules ran. */
  partial?: true;
  /** Present for both JSON v1 and JSON Lines v2 when baselineRatchet is configured. */
  baselineRatchet?: CheckBaselineReport;
  /** Present only when timings are requested. */
  timings?: CheckTiming[];
  react: ReactViolation[];
  queues: QueueCheckFinding[];
  /**
   * Configured rule findings, including Rust source and configuration path checks.
   * postgres-required-comments skips missing or short column comments while
   * a conditional COMMENT leaves their value unknown.
   * Inventory fills retain proven comments and removals. Strict array checks
   * can report an unresolved commented table dropped with CASCADE as unanalyzable.
   */
  rules: RuleFinding[];
  integration: IntegrationFinding[];
  /**
   * Incomplete consumer analysis, including failed prerequisites and documented
   * input limitations. Omitted when none were captured.
   * MSBuild fallback keeps static results, and missing, unreadable or invalid
   * configured .NET projects are reported with `file` and the failure reason.
   * Without the SDK, a malformed imported MSBuild file (such as `Directory.Build.props`)
   * is reported once under its own `file` with the configured projects it affects.
   * Consumer "dotnet" blocks the check and baseline writes. "dotnet-test-filter"
   * is a non-blocking warning and leaves baseline comparison and writes enabled.
   */
  incomplete?: CheckFailure[];
  /** Partner-backed low-effort rules that fell back to maximum analysis; omitted when empty. */
  analysisFallbacks?: AnalysisFallback[];
  /** Present only when requested; declaration evidence, not runtime closure. */
  runnerConfigDeadlines?: RunnerConfigDeadlineEvidence[];
  codebase: UniqueExportFinding[];
  /**
   * Missing saved PostgreSQL catalogs warn once per path when migration files matched.
   * Scoped PostgreSQL query warnings name omitted relations and include known migration locations.
   * Lifecycle checks warn about unresolved types when they could change a match.
   * Materialized view replay warnings identify wildcards with unknown source layouts.
   */
  warnings: string[];
  /**
   * SQL-looking member `.query` calls that were not proven to be executors.
   * Omitted when zero. Not a failure and not part of `warnings`.
   */
  unprovenMemberQuerySql?: number;
  /** Sites behind the count, sorted by file, line, and receiver. Omitted when empty. */
  unprovenMemberQuerySites?: UnprovenMemberQuerySite[];
  /**
   * Non-failing advice, including unused-allow-entry and default unused/invalid disable-directive diagnostics and
   * the `rules`/`codebase` findings of rule applications configured with `severity: advisory`.
   * Table-only plural patterns can be proven unused even when enum creation is conditional.
   */
  advisories: RuleFinding[];
  /** Present only when `includeSqlVerdicts` is requested, including an empty array. */
  sqlVerdicts?: SqlObligationVerdict[];
  /** Distinct executor sites with unresolved whole-statement checks, grouped by rule. */
  sqlSkippedStatements?: Partial<Record<string, number>>;
  /** Present when `includeSuppressed` is requested; empty when no directives matched. */
  suppressed?: SuppressedFinding[];
  /**
   * Reviewed `postgres-bounded-statements` declarations that suppressed that rule
   * for one statement. Omitted when empty. Not a failure.
   */
  acceptedBounds?: AcceptedStatementBound[];
  /** Skipped rules. Always present for partial checks. */
  skippedRules?: SkippedRule[];
  /**
   * Rules skills covering this report's `rules` and `advisories` findings, sorted by name.
   * Omitted when no finding maps to a skill.
   */
  skills?: SkillPointer[];
}

export type SqlVerdictStatus = "violation" | "proven-clear" | "abstain";
export type SqlEvidenceKind = "exact" | "exhaustive-union" | "verified-prefix" | "policy-exemption";
export interface SqlExecutorProfile {
  importSpecifier: string;
  executorNames: string[];
  executorFactoryNames: string[];
  executorOptionProperties?: string[];
  executorTypeNames: string[];
  /** Each name selects an exact export or dotted member path such as sql.unsafe. */
  trustedSqlTags: { module: string; name: string }[];
  sqlLiteralHelpers?: string[];
  sqlIdentifierAssertions?: PostgresSqlIdentifierAssertion[];
  rawSqlTags?: PostgresRawSqlTag[];
}
/** Zero-based ordinal among enabled applications of the same rule in config order. */
export interface SqlRuleApplication {
  index: number;
  name?: string;
}
export interface SqlObligationVerdict {
  profile: SqlExecutorProfile;
  rule: string;
  application?: SqlRuleApplication;
  subcheck: string;
  file: string;
  span: [number, number];
  status: SqlVerdictStatus;
  advisory: boolean;
  evidence?: SqlEvidenceKind;
  knownPrefix?: string;
  helperLines?: number[];
  residualReasons?: string[];
}

export type SuppressedFindingDomain =
  | "react"
  | "queues"
  | "rules"
  | "filesystem"
  | "integration"
  | "codebase"
  | "advisories"
  | "incomplete";

export interface SuppressedFinding {
  domain: SuppressedFindingDomain;
  rule: string;
  file: string;
  /** File containing the suppression directive. */
  sourceFile: string;
  line?: number;
  reason: string;
  directive: {
    kind: "file" | "line" | "nextLine";
    line: number;
  };
}

export interface RuleFinding {
  rule: string;
  file: string;
  /** Source line of the finding, which can be an action inside a PL/pgSQL block. */
  line: number;
  message: string;
  import?: string;
  /** For Rust, C# and Swift forbidden-calls, the repository function selector or an unknown call or syntax reason. */
  target?: string;
  /** Structured reasons a rule could not prove its result; omitted for ordinary findings. */
  causes?: FindingCause[];
  /** Sorted uncovered changed lines in the file anchoring a `coverage-patch` finding. Omitted for other rules. */
  uncoveredLines?: number[];
}

/** One uncertainty cause behind a rule finding. */
export interface FindingCause {
  kind: "unresolved-dispatch" | "traversal-limit" | "unmodeled-generator" | "lint-prerequisite";
  /** Repository-relative call site, or the last module for a traversal limit. */
  file: string;
  line?: number;
  /** Unresolved callee, or the dependent analyzer ID for a lint prerequisite. */
  callee?: string;
  detail: string;
}

export interface IntegrationFinding {
  framework: string;
  suite: string;
  file: string;
  line: number;
  testName?: string;
  describePath?: string[];
  integration?: string;
  message: string;
}

export interface UniqueExportFinding {
  rule: string;
  file: string;
  line: number;
  exportName: string;
  exportKind: string;
  message: string;
}

export type RunnerDeadlineStatus = "notRequested" | "prepared" | "failed";
export interface RunnerConfigDeadlineEvidence {
  framework: "playwright" | "vitest";
  status: RunnerDeadlineStatus;
  configs: ConfigDeadlineEvidence[];
}
export type ConfigDeadlineEvidence =
  | { status: "prepared"; config: string; projects: ProjectDeadlineEvidence[] }
  | { status: "failed"; config: string; error: string };
export interface ProjectDeadlineEvidence {
  config: string | null;
  workspace: boolean;
  policyName: string | null;
  runnerProjectArg: string | null;
  scope: string | null;
  case: DeclaredDeadlineSlot;
  hook: DeclaredDeadlineSlot;
  fixture: DeclaredDeadlineSlot;
}
export type DeclaredDeadlineSlot =
  | { status: "absent" }
  | { status: "known"; milliseconds: number; provenance: DeadlineProvenance }
  | { status: "unknown"; reason: DeclaredDeadlineUnknownReason; provenance: DeadlineProvenance };
export type DeclaredDeadlineUnknownReason =
  | "expression"
  | "nonFinite"
  | "opaqueSpread"
  | "opaqueTestObject"
  | "computedProperty"
  | "unresolvedExtends"
  | "unresolvedInheritance"
  | "unprovedConfigRoot"
  | "accessor"
  | "unsupportedConfigCall"
  | "unprovedBinding";
export interface DeadlineProvenance {
  /** Request-root-relative slash path; outside-root sources retain their path. */
  path: string;
  /** Half-open source byte offsets, never line numbers; null when unavailable. */
  span: [number, number] | null;
  inheritedThrough: DeadlineInheritanceEvidence[];
}
export interface DeadlineInheritanceEvidence {
  path: string;
  project: string | null;
}
