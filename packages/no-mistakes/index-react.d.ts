import type {
  ProjectOptions,
  ReactAnalyzeReport,
  ReactCheckReport,
  ReactComponentFacts,
  ReactReportOptions,
  ReactUsagesReport,
  ReactViolation,
  WithInvocationOptions,
  WithInvocationResult,
} from "./types";

/**
 * Component traits. Files that cannot be read are named on stderr; pass
 * `includeDiagnostics: true` to get them in the result.
 */
export function reactAnalyze(
  options: WithInvocationOptions<ReactReportOptions & { includeDiagnostics: true }>,
): Promise<WithInvocationResult<ReactAnalyzeReport>>;
export function reactAnalyze(
  options?: WithInvocationOptions<ReactReportOptions & { includeDiagnostics?: false }>,
): Promise<ReactComponentFacts[]>;
export function reactAnalyze(
  options?: WithInvocationOptions<ReactReportOptions>,
): Promise<ReactComponentFacts[] | WithInvocationResult<ReactAnalyzeReport>>;
/**
 * Violated component policies. Rejects when a target, or a component below a
 * component without a violation, cannot be read, unless
 * `includeDiagnostics: true` lets the result name the file.
 */
export function reactCheck(
  options: WithInvocationOptions<ReactReportOptions & { includeDiagnostics: true }>,
): Promise<WithInvocationResult<ReactCheckReport>>;
export function reactCheck(
  options?: WithInvocationOptions<ReactReportOptions & { includeDiagnostics?: false }>,
): Promise<ReactViolation[]>;
export function reactCheck(
  options?: WithInvocationOptions<ReactReportOptions>,
): Promise<ReactViolation[] | WithInvocationResult<ReactCheckReport>>;
export function reactUsages(
  options: WithInvocationOptions<ProjectOptions & { target: string }>,
): Promise<WithInvocationResult<ReactUsagesReport>>;
