import type { Unanalyzable } from "./traversal-types";

export interface ContainerImagePolicyOptions {
  /** Registry or repository prefixes allowed for external image references. */
  allowedRegistries: string[];
  /** Require an explicit SHA-256 digest on each checked image. */
  requireDigest?: boolean;
  /** Workflow image expressions approved without static verification. */
  allowedExpressions?: string[];
  /** Repository-relative globs selecting Dockerfiles. */
  dockerfileGlobs?: string[];
  /** Repository-relative globs excluded from all container image checks. */
  excludePaths?: string[];
  /** Policy for image sources that could not be verified, defaulting to report. */
  unanalyzable?: Unanalyzable;
}
