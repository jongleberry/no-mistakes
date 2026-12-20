export interface MemberCallException {
  file: string;
  member: string;
  source: string;
  imported: string;
  local?: string;
  constant?: string;
  option?: string;
  value: string | number | boolean | null;
}
export interface RestrictedMemberReadsOptions {
  members: string[];
  allowCalls?: MemberCallException[];
  message?: string;
}
export interface FactoryTarget {
  source: string;
  factories: string[];
  owners: string[];
}
export interface RestrictedFactoryUsageOptions {
  targets: FactoryTarget[];
  message?: string;
}
export interface NoEagerPromiseFanoutOptions {
  functions: string[];
  combinators?: string[];
  methods?: string[];
  message?: string;
}

export interface NoObjectAssignErrorOptions {
  constructors?: string[];
}

export interface NoTopLevelAwaitOptions {
  allowInImportMetaMain?: boolean;
  message?: string;
}

export interface AwaitCalleeImport {
  source: string;
  imported: string;
}

export interface NoSequentialIndependentAwaitsOptions {
  minRun?: number;
  ignoreCallees?: (string | AwaitCalleeImport)[];
}

export interface ReactNoUsePromiseResolveOptions {
  unanalyzable?: "finding" | "ignore";
}
