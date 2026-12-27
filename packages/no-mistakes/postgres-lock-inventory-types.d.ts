/** Options for `postgresLockInventory()`. */
export interface PostgresLockInventoryOptions {
  /** Project root. Defaults to the current working directory. */
  root?: string;
  /** Path to the no-mistakes config file (e.g. .no-mistakes.yml). Auto-discovered in root if omitted. */
  config?: string;
  /** Create a missing baseline or shrink an existing baseline. Defaults to false. */
  writeBaseline?: boolean;
}

/** Configuration for the opt-in `postgres-lock-inventory` check rule. */
export interface PostgresLockInventoryRuleOptions {
  include?: string[];
  exclude?: string[];
  sqlInclude?: string[];
  importSpecifier?: string;
  executorNames?: string[];
  extraExecutorNames?: string[];
  excludeExecutorNames?: string[];
  executorFactoryNames?: string[];
  executorTypeNames?: string[];
  executorOptionProperties?: string[];
  executorOptions?: { name: string }[];
  /** Each name selects an exact export or dotted member path such as sql.unsafe. */
  trustedSqlTags?: { module: string; name: string }[];
  /** Which argument of a function from `importSpecifier` is SQL, counted from zero; without `statementArgument`, none is. */
  libraryFunctions?: { name: string; statementArgument?: number }[];
  /** Repository-relative path to the JSON baseline. Defaults to `.no-mistakes/postgres-locks.json`. */
  baselineFile?: string;
  /** Alias for `baselineFile`. */
  baseline?: string;
  /**
   * Opt-in mode that baselines per-site counts of unanalyzed inputs alongside resolved
   * lock-site keys. Defaults to `false`.
   */
  baselineUnanalyzed?: boolean;
  helpers?: string[];
  /** Comment prefix required on every inventoried lock site (`missing-reason-comment`). */
  requireReasonComment?: string;
  /** Number of preceding physical lines searched for `requireReasonComment`. Defaults to `1`. */
  reasonCommentWindow?: number;
}

/** One configured PostgreSQL lock site. */
export interface LockInventorySite {
  key: string;
  file: string;
  line: number;
  category: string;
  reasonCategory?: string;
  other?: string;
}

/** A configured SQL site whose lock behavior could not be analyzed. */
export interface UnanalyzedLockSite {
  file: string;
  line: number;
  reason: string;
  key?: string;
}

/** Stable site identity stored in the baseline. */
export interface LockInventoryBaselineSite {
  key: string;
  file: string;
  category: string;
}

/** Unanalyzed input allowance stored in the baseline when `baselineUnanalyzed` is enabled. */
export interface LockInventoryBaselineUnanalyzed {
  file: string;
  key?: string;
  line?: number;
  reason: string;
  count: number;
}

/** Change in unanalyzed input count for one fingerprinted site, or one legacy line/file allowance. */
export interface LockInventoryUnanalyzedDelta {
  file: string;
  key?: string;
  line?: number;
  reason: string;
  baselineCount: number;
  currentCount: number;
}

/** First record of a PostgreSQL lock inventory JSON Lines file. */
export interface LockInventoryBaselineHeader {
  version: 2;
}

export type LockInventoryBaselineRow = LockInventoryBaselineSite | LockInventoryBaselineUnanalyzed;

/** Parsed lines in file order. The on-disk file has no enclosing array. */
export type LockInventoryBaseline = [
  header: LockInventoryBaselineHeader,
  ...rows: LockInventoryBaselineRow[],
];

/** Structured result from `postgresLockInventory()`. */
export interface LockInventoryReport {
  sites: LockInventorySite[];
  reasonCounts?: Record<string, number>;
  counts: Record<string, number>;
  unanalyzed: UnanalyzedLockSite[];
  /** Files whose inventory could not be established. Omitted when every file was scanned. */
  failedScans?: UnanalyzedLockSite[];
  unanalyzedByReason: Record<string, number>;
  unanalyzedByDirectory: Record<string, number>;
  baselineFile: string;
  baselineUnanalyzed: boolean;
  added: LockInventorySite[];
  removed: LockInventoryBaselineSite[];
  /** Inventoried lock sites missing `requireReasonComment` when enabled. */
  unmarked?: LockInventorySite[];
  unanalyzedAdded: LockInventoryUnanalyzedDelta[];
  unanalyzedRemoved: LockInventoryUnanalyzedDelta[];
  baselineUpdated: boolean;
}
