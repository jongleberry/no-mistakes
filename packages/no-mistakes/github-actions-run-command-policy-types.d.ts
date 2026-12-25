import type { Unanalyzable } from "./traversal-types";

export type GithubActionsRunCommandArg = string | string[];

export type GithubActionsRunCommandArgScope = "any" | "positional";

export interface GithubActionsRunCommandForbiddenPattern {
  /** Regular expression matched against arguments in the selected scope. */
  pattern: string;
  /** Arguments to inspect: "any" (default) or "positional" after the subcommand. */
  scope?: GithubActionsRunCommandArgScope;
  /** Optional policy explanation overriding the parent command policy message. */
  message?: string;
}

export interface GithubActionsRunCommandPolicy {
  /** Exact command tokens to match, such as ["gh", "api"] or ["git", "commit"]. */
  command: string[];
  /** Flags known to consume the following argument when written without `=`. */
  valueFlags?: string[];
  /** Optional trigger arguments; when non-empty, apply this policy only if one matches. */
  whenAnyArgs?: GithubActionsRunCommandArg[];
  /** Optional exemption arguments; when any matches, skip this policy. */
  unlessAnyArgs?: GithubActionsRunCommandArg[];
  /** Arguments or adjacent token pairs that must all be present. */
  requireArgs?: GithubActionsRunCommandArg[];
  /** Alternative arguments or adjacent token pairs; at least one must be present. */
  requireAnyArgs?: GithubActionsRunCommandArg[];
  /** Forbidden regular expression patterns checked against arguments. */
  forbidArgPatterns?: GithubActionsRunCommandForbiddenPattern[];
  /** Env names required on every matching invocation. */
  requireEnv?: string[];
  /** Optional explanation appended to violations from this policy. */
  message?: string;
}

export interface GithubActionsRunCommandRequireWrapper {
  /** Command every external command must run under, such as "timeout". */
  command: string;
  /**
   * Commands allowed to run without it, in the same token form as `commands[].command`.
   * The first token is a file name, which also matches under a variable folder: "$DIR/name.sh".
   */
  except?: string[][];
  /** Most commands one `run` step may start under it one after another, at least 1. Defaults to no limit. */
  maxPerStep?: number;
}

export interface GithubActionsRunCommandPolicyOptions {
  /** Command policies to enforce. Defaults to []; nothing is reported unless this or `requireWrapper` is set. */
  commands?: GithubActionsRunCommandPolicy[];
  /** Require every external command to run under a wrapper. Defaults to off. */
  requireWrapper?: GithubActionsRunCommandRequireWrapper;
  /** Optional repo-relative globs narrowing checked workflow and composite-action files. */
  include?: string[];
  /** Optional repo-relative globs selecting standalone shell scripts to check. */
  shellFiles?: string[];
  /** Policy for unparsable commands (default: "advise"). */
  unanalyzable?: Unanalyzable;
}
