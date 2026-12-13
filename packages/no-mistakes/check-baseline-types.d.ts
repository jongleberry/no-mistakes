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

export interface CheckBaselineReport {
  baselineFile: string;
  baselineUpdated: boolean;
  counts: Partial<Record<CheckBaselineKind, CheckBaselineCounts>>;
  new: CheckBaselineSite[];
  baselined: CheckBaselineSite[];
  exempted: CheckBaselineSite[];
  stale: CheckBaselineEntry[];
  growth?: CheckBaselineGrowth[];
}
