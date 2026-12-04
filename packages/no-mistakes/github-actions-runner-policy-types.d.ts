import type { Unanalyzable } from "./traversal-types";

export interface GithubActionsRunnerLabelRestriction {
  /** Disallow the services mapping on jobs using this label. */
  disallowServices?: boolean;
  /** Disallow matching action references on jobs using this label. */
  disallowedActionPrefixes?: string[];
}

export interface GithubActionsRunnerPolicyOptions {
  /** Exact spellings of permitted runner labels. */
  allowedLabels?: string[];
  /** A bare or workflow-qualified job ID mapped to its required label spelling. */
  requiredJobs?: Record<string, string>;
  /** Each label mapped to the exact set of workflow-qualified jobs using it. */
  exactLabelJobs?: Record<string, string[]>;
  /** Restrictions keyed by case-insensitive runner label. */
  restrictedLabels?: Record<string, GithubActionsRunnerLabelRestriction>;
  /** Repository-relative globs excluded from all runner policy checks. */
  excludePaths?: string[];
  /** Policy for unresolved workflows or jobs, defaulting to report. */
  unanalyzable?: Unanalyzable;
}
