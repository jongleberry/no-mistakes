export type CheckBaselineKind = "unanalyzable" | "unproven-query" | `advisory:${string}`;

export interface CheckBaselineEntry {
  kind: CheckBaselineKind;
  file: string;
  fingerprint: string;
  count: number;
  analysisProfiles?: string[];
}

export interface CheckBaselineSite {
  kind: CheckBaselineKind;
  file: string;
  line?: number;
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

export interface CheckBaselineReport {
  baselineFile: string;
  baselineUpdated: boolean;
  counts: Partial<Record<CheckBaselineKind, CheckBaselineCounts>>;
  new: CheckBaselineSite[];
  baselined: CheckBaselineSite[];
  exempted: CheckBaselineSite[];
  stale: CheckBaselineEntry[];
}
