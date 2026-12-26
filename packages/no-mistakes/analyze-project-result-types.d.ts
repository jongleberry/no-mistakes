import type { AnalyzeProjectReportRequest } from "./analyze-project-types";
import type { JobsPoolWarning } from "./invocation-types";
import type { EffectsReport, RscCallersReport } from "./named-query-types";

/** Discriminant for `analyzeProject()` report requests and result entries. */
export type AnalyzeProjectReportType = AnalyzeProjectReportRequest["type"];

/** Unspecified and unmapped report kinds retain an unknown payload. */
export type AnalyzeProjectReportResult<
  T extends AnalyzeProjectReportType = AnalyzeProjectReportType,
> = T extends "effects" ? EffectsReport : T extends "rscCallers" ? RscCallersReport : unknown;

/** Base interface for consumers that extend a report or specify its kind. */
export interface AnalyzeProjectReport<
  T extends AnalyzeProjectReportType = AnalyzeProjectReportType,
> {
  id?: string;
  type: T;
  result: AnalyzeProjectReportResult<T>;
}

/** Checking an entry's type narrows its result to the corresponding payload. */
export type AnalyzeProjectReportEntry = {
  [T in AnalyzeProjectReportType]: AnalyzeProjectReport<T>;
}[AnalyzeProjectReportType];

export interface AnalyzeProjectResult {
  reports: AnalyzeProjectReportEntry[];
  /**
   * Set when this call's resolved `jobs` differs from the process-wide Rayon pool.
   * Omitted when the pool was just created or the resolved count already matches.
   * Other analysis JSON objects use the same optional field.
   */
  jobsPoolWarning?: JobsPoolWarning;
}
