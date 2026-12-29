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
export * from "./restricted-jsx-options";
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

export type RuleUnanalyzable = "finding" | "ignore";

export interface NoVitestSequentialOptions {
  unanalyzable?: RuleUnanalyzable;
}

export interface VitestMockTestFileNamingOptions {
  unanalyzable?: RuleUnanalyzable;
}

export type RestrictedApiTarget = RestrictedApiTargetFields &
  (
    | { source?: string; sourcePattern?: never }
    | {
        source?: never;
        /** Glob or `/regex/` for the module specifier as written, in place of `source`. */
        sourcePattern: string;
      }
  );

export interface RestrictedApiTargetFields {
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
  /** Also match `propertyNamePattern` against interface and type literal members. */
  includeTypeMembers?: boolean;
  /** Report every static import and `export ... from` declaration of the target's module. */
  allImportDeclarations?: boolean;
  /** Allow import() for this target, including typed mock specifiers. */
  allowDynamicImports?: boolean;
  /** Also match subpaths of the target's module, such as `pkg/sub` for `pkg`. */
  includeSubpaths?: boolean;
}

export interface RestrictedApiUsageOptions {
  includeTypeImports?: boolean;
  /** Report `import()` and `require()` whose specifier this file does not fully spell. */
  reportComputedSpecifiers?: boolean;
  targets?: RestrictedApiTarget[];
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
  /** Globs or `/regex/` for the getter's first argument; template expressions read as `{}`. */
  getterPathPatterns?: string[];
  /** Restrict path filtering to inferred fetches. Explicit nullable returns bypass it. */
  getterPathPatternsOnlyForInferred?: boolean;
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
  staticOnly?: boolean;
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
  identifierNamePatterns?: string[];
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
  forbiddenSiblingOptions?: ForbiddenSiblingOption[];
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
  checkReporterArguments?: boolean;
  checkedPathPatterns?: string[];
  allowedPathPatterns?: string[];
}
