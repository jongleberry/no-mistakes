import type { Unanalyzable } from "./traversal-types";

export interface GithubActionsDockerHostPortsOptions {
  unanalyzable?: Unanalyzable;
  /** Require a literal non-root user when a container bind-mounts the workspace. */
  requireWorkspaceUser?: boolean;
}
