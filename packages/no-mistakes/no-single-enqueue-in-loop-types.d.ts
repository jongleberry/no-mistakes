export interface NoSingleEnqueueInLoopTarget {
  module: string;
  export: string;
}

export interface NoSingleEnqueueInLoopOptions {
  /** Imported targets match renamed barrel re-exports by callable identity across resolved module spellings. Static methods use the exported class and method name. */
  single?: NoSingleEnqueueInLoopTarget[];
  bulk?: NoSingleEnqueueInLoopTarget[];
  singleExportPattern?: string;
  bulkExportPattern?: string;
  moduleGlobs?: string[];
}
