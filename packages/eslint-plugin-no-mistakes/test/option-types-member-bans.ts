import type {
  CatchReporterSelector,
  ForbiddenMemberChain,
  ForbiddenMemberChainMode,
  ForbiddenMemberChainsOptions,
  ForbiddenSiblingOption,
  NoFixedStringCatchReportOptions,
  OptionLiteralValue,
  RequireOptionsOnImportedCallOptions,
  RequireOptionsOnImportedCallTarget,
  RestrictedApiTarget,
  RestrictedApiUsageOptions,
  ServerRequireNullableFetchWrapperOptions,
} from "../src/index.js";

export const mode: ForbiddenMemberChainMode = "mutation";
export const chain: ForbiddenMemberChain = {
  path: "process.env",
  mode,
  message: "Do not mutate process.env.",
};
export const chainOptions: ForbiddenMemberChainsOptions = {
  chains: [chain, { receiver: "*", path: "items.add", staticOnly: true, message: "Use addItem." }],
};
export const invalidChainMode: ForbiddenMemberChain = {
  path: "process.env",
  // @ts-expect-error Mode must be "all" or "mutation".
  mode: "write",
  message: "Bad mode.",
};

export const literalValue: OptionLiteralValue = "debounce";
export const siblingConflict: ForbiddenSiblingOption = {
  objectPath: ["deduplication"],
  whenProperty: "mode",
  whenValue: literalValue,
  forbidProperty: "ttl",
};
export const invalidSiblingValue: ForbiddenSiblingOption = {
  whenProperty: "mode",
  // @ts-expect-error whenValue must be string, number, boolean, or null.
  whenValue: undefined,
  forbidProperty: "ttl",
};
export const callTarget: RequireOptionsOnImportedCallTarget = {
  sourceSpecifierPatterns: ["@fixture/jobs"],
  calleeNamePatterns: ["enqueue"],
  optionsPosition: 1,
  forbiddenSiblingOptions: [siblingConflict],
};
export const localCallTarget: RequireOptionsOnImportedCallTarget = {
  localNamePatterns: ["createSyntheticResponse"],
  optionsPosition: 1,
  requiredProperties: ["safety_identifier"],
};
export const identifierCallTarget: RequireOptionsOnImportedCallTarget = {
  identifierNamePatterns: ["submit"],
  optionsPosition: 1,
  requiredProperties: ["tag"],
};
export const callOptions: RequireOptionsOnImportedCallOptions = {
  forbiddenSiblingOptions: [siblingConflict],
  targets: [callTarget, localCallTarget, identifierCallTarget],
};
export const sourceBan: RestrictedApiTarget = {
  source: "pkg",
  importedNamePattern: ".*",
  allImportDeclarations: true,
  allowDynamicImports: true,
  includeSubpaths: true,
};

export const reporter: CatchReporterSelector = {
  source: "@example/ui",
  imported: "toast",
  member: "error",
};
export const catchOptions: NoFixedStringCatchReportOptions = {
  reporters: ["toast.error", { callee: ["*.reportError"] }, reporter],
  checkedPathPatterns: ["src/**"],
  checkReporterArguments: true,
};
export const invalidCatchReporter: NoFixedStringCatchReportOptions = {
  // @ts-expect-error Reporter entry must match CatchReporterSelector.
  reporters: [42],
};
export const familyBan: RestrictedApiTarget = {
  sourcePattern: "@pgsql/*",
  importedNamePattern: ".*",
  includeSubpaths: true,
};
export const typeMemberBan: RestrictedApiTarget = {
  propertyNamePattern: "^LIMITER_",
  includeTypeMembers: true,
};
// @ts-expect-error A target sets source or sourcePattern, not both.
export const bothSources: RestrictedApiTarget = {
  source: "acorn",
  sourcePattern: "acorn*",
  importedNamePattern: ".*",
};
export const computedOnly: RestrictedApiUsageOptions = { reportComputedSpecifiers: true };
export const getterPaths: ServerRequireNullableFetchWrapperOptions = {
  getterCalleePatterns: ["^serverApi\\.get$"],
  requiredWrapperCallee: "nullableEntity",
  getterPathPatterns: ["**/things/{}"],
  getterPathPatternsOnlyForInferred: true,
};
