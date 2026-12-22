import type { Unanalyzable } from "./traversal-types";

export interface GhApiArgumentSafetyOptions {
  /** Custom message for missing explicit `-X` / `--method` findings. */
  methodMessage?: string;
  /** Custom message for unquoted shell character findings. */
  shellQuotingMessage?: string;
  /** Policy for unanalyzable `gh api` invocations. */
  unanalyzable?: Unanalyzable;
}
