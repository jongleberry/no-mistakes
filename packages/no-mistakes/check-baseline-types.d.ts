export type CheckBaselineKind = "unanalyzable" | "unproven-query" | `advisory:${string}`;

export interface CheckBaselineEntry {
  kind: CheckBaselineKind;
  file: string;
  /** Opaque identity. Coverage advisories include the enclosing declaration when available. */
  fingerprint: string;
  count: number;
  analysisProfiles?: string[];
}

export interface CheckBaselineSite {
  kind: CheckBaselineKind;
  file: string;
  line?: number;
  /** Opaque identity. Coverage advisories include the enclosing declaration when available. */
  fingerprint: string;
  exemption?: string;
  message?: string;
}

export interface CheckBaselineCounts {
  new: number;
  baselined: number;
  exempted: number;
  stale: number;
}

export interface CheckBaselineGrowth {
  kind: CheckBaselineKind;
  previous: number;
  current: number;
  added: number;
  files: Record<string, number>;
}

export interface CheckBaselineMoveLocation {
  file: string;
  line: number;
}

export interface CheckBaselineComplexityMove {
  symbol: string;
  fingerprint: string;
  sources: string[];
  candidates: CheckBaselineMoveLocation[];
  /** Present only for a unique one-to-one match. */
  transferId?: string;
}

export interface CheckBaselineReport {
  complexityMoves?: CheckBaselineComplexityMove[];
  baselineFile: string;
  baselineUpdated: boolean;
  counts: Partial<Record<CheckBaselineKind, CheckBaselineCounts>>;
  new: CheckBaselineSite[];
  baselined: CheckBaselineSite[];
  exempted: CheckBaselineSite[];
  /** Includes old SQL helper allowances once coverage proves that their callers and local findings are gone. */
  stale: CheckBaselineEntry[];
  growth?: CheckBaselineGrowth[];
}
