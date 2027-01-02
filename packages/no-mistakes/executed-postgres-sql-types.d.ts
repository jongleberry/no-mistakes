export interface PostgresExecutorSyntax {
  taggedTemplates?: boolean;
  globalExecutors?: string[];
  rawQueryMethods?: string[];
  transactionMethods?: string[];
}

export interface ExecutedPostgresSource {
  fileName: string;
  source: string;
}

export interface ExecutedPostgresTrustedSqlTag {
  module: string;
  /** Named export or exact dotted member path, before local renaming. */
  name: string;
}

export interface ExecutedPostgresResolvedImport {
  fromFileName: string;
  specifier: string;
  toFileName: string;
}

export interface ExecutedPostgresSqlOptions<Diagnostics extends boolean = false> {
  sources: ExecutedPostgresSource[];
  /** Module whose named imports provide the configured executors. */
  importSpecifier: string;
  /** Replaces default executor names; mutually exclusive with extraExecutorNames. */
  executorNames?: string[];
  /** Extends query/read/write; mutually exclusive with executorNames. */
  extraExecutorNames?: string[];
  /** Removes names after replacement/defaults and extras are selected. */
  excludeExecutorNames?: string[];
  executorSyntax?: PostgresExecutorSyntax;
  executorFactoryNames?: string[];
  executorTypeNames?: string[];
  /** Each name selects an exact export or dotted member path such as sql.unsafe. */
  trustedSqlTags?: ExecutedPostgresTrustedSqlTag[];
  /** Opt in to import-aware SQL value/effect projection among supplied sources. */
  resolveImports?: boolean;
  /** Explicit edges for aliases or package imports; relative supplied paths resolve automatically. */
  resolvedImports?: ExecutedPostgresResolvedImport[];
  /** Include executor-type and unresolved-receiver diagnostics without treating them as SQL. */
  includeDiagnostics?: Diagnostics;
}

export type ExecutedPostgresSqlKind = "inline" | "immutableLocal" | "composed" | "dynamic";

/** Read or write by the statement's syntax; `unknown` when the syntax cannot tell. */
export type ExecutedPostgresSqlAccess = "read" | "write" | "unknown";

export interface ExecutedPostgresSql {
  fileName: string;
  /** One-based line of the executor call. */
  line: number;
  annotation: string | null;
  /** Parameterizing tag binds use $N; other recovered holes use sql_placeholder_N. */
  sqlText: string | null;
  /** False when full SQL could not be proven, including generated binds. */
  complete: boolean;
  /** True only when all incompleteness is from generated value binds. Classify with `access`; parse to check the shape. */
  onlyValuePlaceholders: boolean;
  kind: ExecutedPostgresSqlKind;
  /** Evaluator blocker; null for complete SQL or proven generated value binds. */
  incompleteReason: string | null;
  /** Classifies `sqlText`, also when it is incomplete; `unknown` without text. */
  access: ExecutedPostgresSqlAccess;
}

/** Omitted member-call sites grouped by their imported receiver type identity. */
export interface UndeclaredExecutorTypeSummary {
  type: string;
  module: string;
  count: number;
}

/** Configured imported receiver types whose call ownership is still unresolved. */
export type UnresolvedExecutorReceiverSummary = UndeclaredExecutorTypeSummary;

export interface ExecutedPostgresSqlReport {
  statements: ExecutedPostgresSql[];
  /** Sorted by type, then module; empty when no undeclared receiver types were found. */
  undeclaredExecutorTypes: UndeclaredExecutorTypeSummary[];
  /** Configured types with unsupported receiver shapes, sorted by type and module. */
  unresolvedExecutorReceivers: UnresolvedExecutorReceiverSummary[];
}

export interface PostgresSqlHelper {
  module: string;
  name: string;
}

export interface PostgresSqlOutputOptions {
  helpers?: PostgresSqlHelper[];
}

export interface PostgresSqlOutputRequest extends ExecutedPostgresSqlOptions<boolean> {
  sqlOutputs: PostgresSqlOutputOptions;
}

export type PostgresSqlOutputKind = "returned" | "exported" | "pushed" | "appended" | "executed";

export interface PostgresSqlOutputCondition {
  parameter: string;
  /** UTF-8 byte offset of the parameter identifier in fileName. */
  declarationStart: number;
  value: boolean;
}

export interface PostgresSqlOutput {
  condition?: PostgresSqlOutputCondition;
  fileName: string;
  kind: PostgresSqlOutputKind;
  /** Half-open UTF-8 byte offsets of the value expression or executor call. */
  start: number;
  end: number;
  sqlText: string | null;
  complete: boolean;
  incompleteReason: string | null;
  helpers: PostgresSqlHelper[];
}

export interface PostgresSqlOutputReport extends ExecutedPostgresSqlReport {
  sqlOutputs: PostgresSqlOutput[];
}

export function extractExecutedPostgresSql(
  options: PostgresSqlOutputRequest,
): Promise<PostgresSqlOutputReport>;
/** Extract configured PostgreSQL executor calls from supplied TS/JS source. */
export function extractExecutedPostgresSql(
  options: ExecutedPostgresSqlOptions<true> & { includeDiagnostics: true },
): Promise<ExecutedPostgresSqlReport>;
export function extractExecutedPostgresSql(
  options: ExecutedPostgresSqlOptions,
): Promise<ExecutedPostgresSql[]>;
export function extractExecutedPostgresSql(
  options: ExecutedPostgresSqlOptions<boolean>,
): Promise<ExecutedPostgresSql[] | ExecutedPostgresSqlReport>;
