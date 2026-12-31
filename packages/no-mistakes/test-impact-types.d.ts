export interface ImpactReason {
  changedFile: string;
  /** Dependency path. Export-level barrel and HTTP client hops use `file#export`. */
  path: string[];
  via: string[];
  /** When present, aligns index-for-index with `via`. */
  viaDetails?: Array<ImpactEdgeDetail | null>;
}

export type ImpactEdgeDetail =
  | ResourceImpactEdgeDetail
  | VitestSetupImpactEdgeDetail
  | JsonAssetKeyImpactEdgeDetail;

export interface JsonAssetKeyImpactEdgeDetail {
  type: "json-asset-key";
  /** Keys used by the next file in the reason path, including final aliases after keyJoin.
   * Wrapped arrays retain aliases for both the array path and the edited record. */
  keys: string[];
}

export interface ResourceImpactEdgeDetail {
  type: "resource";
  consumerFile: string;
  callSites: ResourceCallSite[];
}

export type VitestSetupField =
  | "setupFiles"
  | "setupFilesAfterEnv"
  | "globalSetup"
  | "globalTeardown"
  | "runner"
  | "environment"
  | "snapshotEnvironment"
  | "poolOptions.workers"
  | "cloudflareTest";

export interface VitestSetupImpactEdgeDetail {
  type: "vitest-setup";
  field: VitestSetupField;
}

export interface ResourceCallSite {
  callKind: ResourceCallKind;
  line: number;
}

/** Static file read, glob, HTML module script or `new URL("./file", import.meta.url)` that created a resource edge. */
export type ResourceCallKind =
  | "read-file"
  | "read-file-sync"
  | "read-directory"
  | "read-directory-sync"
  | "glob"
  | "html-module-script"
  | "glob-sync"
  | "module-url"
  | "worker-url";
