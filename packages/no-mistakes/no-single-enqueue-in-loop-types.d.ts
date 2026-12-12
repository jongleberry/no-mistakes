export interface NoSingleEnqueueInLoopTarget {
  module: string;
  export: string;
}

export interface NoSingleEnqueueInLoopOptions {
  /** Explicit targets also match calls through renamed barrel re-exports. */
  single?: NoSingleEnqueueInLoopTarget[];
  bulk?: NoSingleEnqueueInLoopTarget[];
  singleExportPattern?: string;
  bulkExportPattern?: string;
  moduleGlobs?: string[];
}
