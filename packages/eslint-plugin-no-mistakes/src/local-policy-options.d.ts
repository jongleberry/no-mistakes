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
export type RestrictedJsxAttributeValue = string | number | boolean | null;
export interface RestrictedJsxElementSelector {
  element: string;
  source?: never;
  imported?: never;
}
export interface RestrictedJsxImportSelector {
  source: string;
  imported: string;
  element?: never;
}
export type RestrictedJsxSelector = RestrictedJsxElementSelector | RestrictedJsxImportSelector;
export interface RestrictedJsxForbidCondition {
  attribute?: never;
  value?: never;
  requiredProp?: never;
  reportSpread?: never;
  message: string;
}
export interface RestrictedJsxAttributeCondition {
  attribute: string;
  value: RestrictedJsxAttributeValue;
  requiredProp?: never;
  reportSpread?: never;
  message: string;
}
export interface RestrictedJsxRequiredPropCondition {
  requiredProp: string;
  reportSpread?: boolean;
  attribute?: never;
  value?: never;
  message: string;
}
export type RestrictedJsxTarget = RestrictedJsxSelector &
  (
    | RestrictedJsxForbidCondition
    | RestrictedJsxAttributeCondition
    | RestrictedJsxRequiredPropCondition
  );
export interface RestrictedJsxOptions {
  targets: RestrictedJsxTarget[];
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

export interface RestrictedApiTarget {
  source?: string;
  importedNamePattern?: string;
  callNamePattern?: string;
  discardedResultOnly?: boolean;
  referenceNamePattern?: string;
  declarationNamePattern?: string;
  propertyNamePattern?: string;
  destructureNamePattern?: string;
  constructNamePattern?: string;
  constructArgumentCount?: number;
  message?: string;
}

export interface RestrictedApiUsageOptions {
  includeTypeImports?: boolean;
  targets: RestrictedApiTarget[];
}
export interface NextjsNoManualScriptTagsOptions {
  allowInlineScriptIds?: string[];
  allowInlineScriptIdPatterns?: string[];
  structuredDataComponent?: string;
  structuredDataMessage?: string;
  unanalyzable?: "finding" | "ignore";
}

export interface ServerRequireNullableFetchWrapperOptions {
  includePathPatterns?: string[];
  excludePathPatterns?: string[];
  getterCalleePatterns: string[];
  requiredWrapperCallee: string;
  nullableReturnTypeNames?: string[];
  inferNullableFromTopLevelEntityPath?: boolean;
  topLevelEntityPathPatterns?: string[];
  unanalyzable?: "finding" | "ignore";
}

export interface TsNoConstAliasesOptions {
  unanalyzable?: "finding" | "ignore";
}

export interface TsNoExportRenamingOptions {
  allowDefaultReExports?: boolean;
  includePathPatterns?: string[];
  unanalyzable?: "finding" | "ignore";
}

export type ForbiddenMemberChainMode = "all" | "mutation";

export interface ForbiddenMemberChain {
  path: string | string[];
  receiver?: string;
  mode?: ForbiddenMemberChainMode;
  message: string;
}

export interface ForbiddenMemberChainsOptions {
  chains?: ForbiddenMemberChain[];
}

export type OptionLiteralValue = string | number | boolean | null;

export interface ForbiddenSiblingOption {
  objectPath?: string | string[];
  whenProperty: string;
  whenValue: OptionLiteralValue;
  forbidProperty: string;
  message?: string;
}

export interface RequireOptionsOnImportedCallTarget {
  sourceSpecifierPatterns?: string[];
  globalNamePatterns?: string[];
  localNamePatterns?: string[];
  receiverPatterns?: string[];
  calleeNamePatterns?: string[];
  optionsPosition: number;
  requiredProperties?: string[];
  forbiddenSiblingOptions?: ForbiddenSiblingOption[];
  propertyMatch?: "any" | "all";
  message?: string;
  allowedValueCallees?: Record<string, string[]>;
  allowShorthand?: boolean;
  maxArguments?: number;
}

export interface RequireOptionsOnImportedCallOptions {
  targets?: RequireOptionsOnImportedCallTarget[];
  message?: string;
  checkedPathPatterns?: string[];
  allowedPathPatterns?: string[];
}

export type CatchReporterSelector =
  | string
  | { callee: string | string[]; message?: string }
  | { source: string; imported: string; member?: string | string[]; message?: string };

export interface NoFixedStringCatchReportOptions {
  reporters?: CatchReporterSelector[];
  message?: string;
  checkedPathPatterns?: string[];
  allowedPathPatterns?: string[];
}
