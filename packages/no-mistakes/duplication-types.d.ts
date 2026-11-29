/** First-match folder thresholds for duplication. */
export interface DuplicationFolderThreshold {
  paths: string[];
  minLines?: number;
  /** Fraction from 0.5 to 1, inclusive. */
  minSimilarity?: number;
}

/** A grandfathered pair of clone spans. */
export interface DuplicationBaselineEntry {
  file: string;
  /** The target printed by the duplication finding. */
  symbol: string;
  /** The largest allowed matched-line count in either fragment. */
  max: number;
  reason?: string;
}

/** Version 1 duplication baseline file. */
export interface DuplicationBaseline {
  version: 1;
  entries: DuplicationBaselineEntry[];
}

/** Options for the opt-in JavaScript and TypeScript duplication rule. */
export interface DuplicationRuleOptions {
  minLines?: number;
  minTokens?: number;
  /** Fraction from 0.5 to 1, inclusive. */
  minSimilarity?: number;
  maxGapLines?: number;
  thresholds?: DuplicationFolderThreshold[];
  baselineFile?: string;
  exceptions?: DuplicationBaselineEntry[];
}
