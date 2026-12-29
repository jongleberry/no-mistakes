import type * as Policy from "./local-policy-options";
import type { ESLint } from "eslint";
import type { OpenAiNoChatCompletionsOptions as OpenAiChatOptions } from "./openai-no-chat-completions-options";
import type {
  PaginationNoExactLimitHasNextOptions as PaginationOptions,
  PaginationUnverifiedLength as PaginationLength,
  PaginationUnverifiedLengthScope as PaginationLengthScope,
  PaginationUnverifiedLengthTarget as PaginationLengthTarget,
} from "./pagination-options";
import type * as PgOptions from "./postgres-options";
import type { TestNoUnfailableAssertionCode as UnfailableAssertionCode } from "./unfailable-assertion-options";

declare const plugin: ESLint.Plugin;
declare namespace plugin {
  export type PlaywrightNoMetaChordOptions = import("./portable-options").MetaChordOptions & {
    pageCallbackFixtures?: string[];
  };
  export type AsyncOperationImport = import("./portable-options").AsyncOperationImport;
  export type AsyncOperationImportPattern =
    import("./portable-options").AsyncOperationImportPattern;
  export type TestNoAsyncToThrowOptions = import("./portable-options").TestNoAsyncToThrowOptions;

  export type MemberCallException = Policy.MemberCallException;
  export type RestrictedMemberReadsOptions = Policy.RestrictedMemberReadsOptions;
  export type FactoryTarget = Policy.FactoryTarget;
  export type RestrictedFactoryUsageOptions = Policy.RestrictedFactoryUsageOptions;
  export type RestrictedJsxAttributeValue = Policy.RestrictedJsxAttributeValue;
  export type RestrictedJsxTarget = Policy.RestrictedJsxTarget;
  export type RestrictedJsxOptions = Policy.RestrictedJsxOptions;
  export type RestrictedApiTarget = Policy.RestrictedApiTarget;
  export type RestrictedApiUsageOptions = Policy.RestrictedApiUsageOptions;
  export type NoEagerPromiseFanoutOptions = Policy.NoEagerPromiseFanoutOptions;
  export interface NoObjectAssignErrorOptions extends Policy.NoObjectAssignErrorOptions {}

  export type AwaitCalleeImport = Policy.AwaitCalleeImport;
  export interface NoSequentialIndependentAwaitsOptions
    extends Policy.NoSequentialIndependentAwaitsOptions {}

  export type PaginationNoExactLimitHasNextOptions = PaginationOptions;
  export type PaginationUnverifiedLength = PaginationLength;
  export type PaginationUnverifiedLengthScope = PaginationLengthScope;
  export type PaginationUnverifiedLengthTarget = PaginationLengthTarget;

  export interface NoTopLevelAwaitOptions extends Policy.NoTopLevelAwaitOptions {}

  export type OpenAiNoChatCompletionsOptions = OpenAiChatOptions;

  export type PlaywrightTimeoutExportRole = "assertion" | "ordinary" | "opaque";

  export interface PlaywrightTestTimeoutCapOptions {
    max?: number;
    fixtureMax?: number;
    unknownValues?: "ignore" | "finding";
    configUnknownValues?: "inherit" | "defer-to-runner";
    registrationPackages?: string[];
    exportRoles?: Record<string, Record<string, PlaywrightTimeoutExportRole>>;
    configFiles?: string[];
    banOverrides?: boolean;
    overrideTestNames?: string[];
  }

  export type PlaywrightRuleUnanalyzable = "finding" | "ignore";

  /** @deprecated Use PlaywrightRuleUnanalyzable. Removed in 0.111.0. */
  export type PlaywrightNoBrowserNewPageUnanalyzable = PlaywrightRuleUnanalyzable;

  export type RuleUnanalyzable = "finding" | "ignore";

  export interface PlaywrightNoAbsenceOnlyAssertionsOptions {
    registrationPackages?: string[];
    positiveAssertionHelpers?: string[];
  }

  export interface PlaywrightNoBrowserNewPageOptions {
    fixtureName?: string;
    browserFixtureName?: string;
    registrationPackages?: string[];
    unanalyzable?: PlaywrightRuleUnanalyzable;
    message?: string;
  }

  export interface PlaywrightAssertionTimeoutCapOptions {
    max?: number;
    unanalyzable?: PlaywrightRuleUnanalyzable;
  }

  export interface PlaywrightNoHoistedUniqueTokenOptions {
    tokenFactories?: string[];
    unanalyzable?: PlaywrightRuleUnanalyzable;
  }

  export interface PlaywrightRequireInteractiveTestIdOptions {
    selectorAttributes?: string[];
    interactiveComponents?: string[];
    slotProps?: string[];
    unanalyzable?: PlaywrightRuleUnanalyzable;
  }

  export type PlaywrightAssertAfterNavigationOptions =
    import("./portable-options").MetaChordOptions;
  export type PlaywrightNoVoidedLocatorOptions = import("./portable-options").MetaChordOptions;
  export type PlaywrightRequireInteractionOptions = import("./portable-options").InteractionOptions;

  export interface PlaywrightNoRawScrollPaginationOptions {
    cursorParams?: string[];
    scrollHelper?: string;
    sentinelLocatorNames?: string[];
    sentinelTestIds?: string[];
  }

  export interface NoVitestSequentialOptions {
    unanalyzable?: RuleUnanalyzable;
  }

  export interface VitestMockTestFileNamingOptions {
    unanalyzable?: RuleUnanalyzable;
  }

  export interface ModuleMockIntegrationExports {
    specifiers?: string[];
    sourcePathTemplates?: string[];
    specifierPrefix?: string;
    extensions?: string[];
    reexportExtensions?: string[];
    markerRegex?: string;
  }

  export interface ModuleMockBoundaryOptions {
    internalSpecifiers?: string[];
    includePathPatterns?: string[];
    excludePathPatterns?: string[];
    requireLiteralSpecifiers?: boolean;
    baseline?: [string, string, number][];
    integrationExports?: ModuleMockIntegrationExports;
    unanalyzable?: RuleUnanalyzable;
  }

  export type ModuleMockPreservingHelper = import("./portable-options").ModuleMockPreservingHelper;

  export interface ModuleMockPreserveExportsOptions {
    internalSpecifiers?: string[];
    includePathPatterns?: string[];
    excludePathPatterns?: string[];
    baseline?: [string, string][];
    preservingHelpers?: ModuleMockPreservingHelper[];
    unanalyzable?: RuleUnanalyzable;
  }

  export interface TestNoDelayedRejectsOptions {
    unanalyzable?: RuleUnanalyzable;
  }

  export interface TestNoErrorMessageMatchingOptions {
    unanalyzable?: RuleUnanalyzable;
  }

  export interface TestNoFixedTempPathsOptions {
    unanalyzable?: RuleUnanalyzable;
  }

  export interface TestNoSharedStateOptions {
    allowBeforeAllAssignments?: boolean;
    unanalyzable?: RuleUnanalyzable;
  }

  export type TestNoSkipModifier = "skip" | "skipIf" | "runIf" | "only" | "todo" | "fixme";

  export interface TestNoSkipsOptions {
    allow?: TestNoSkipModifier[];
    testModules?: string[];
    unanalyzable?: RuleUnanalyzable;
  }

  export interface TestNoConfigMirrorParser {
    module: string;
    name: string;
  }

  export interface TestNoConfigMirrorAssertionOptions {
    fixtureDirs?: string[];
    parsers?: TestNoConfigMirrorParser[];
  }

  export interface TestNoWallTimeAssertionsOptions {
    allowedPaths?: string[];
    unanalyzable?: RuleUnanalyzable;
  }

  export interface TestNoTypedEnqueueFakeOptions {
    singleExportPattern?: string;
    moduleGlobs?: string[];
    unanalyzable?: RuleUnanalyzable;
  }

  export type TestNoUnfailableAssertionCode = UnfailableAssertionCode;

  export type TestNoUnfailableAssertionSeverity = "error" | "advisory" | "off";

  export type TestNoUnfailableAssertionReport = "all" | "error" | "advisory";

  export interface TestNoUnfailableAssertionOptions {
    severities?: Partial<Record<TestNoUnfailableAssertionCode, TestNoUnfailableAssertionSeverity>>;
    report?: TestNoUnfailableAssertionReport;
    jestDomSetup?: boolean;
    expectSources?: string[];
  }

  export type NoLocaleLessDateFormatOptions =
    import("./portable-options").NoLocaleLessDateFormatOptions;

  export type PostgresNoExecutorAdapterMode = PgOptions.PostgresNoExecutorAdapterMode;

  export type PostgresUnanalyzable = PgOptions.PostgresUnanalyzable;

  export type PostgresExecutorOptions = PgOptions.PostgresExecutorOptions;
  export type PostgresNoManualTransactionOptions = PgOptions.PostgresNoManualTransactionOptions;

  export type NoUnboundedDrainLoopOptions = PgOptions.NoUnboundedDrainLoopOptions;

  export type PostgresNonWritingCallee = PgOptions.PostgresNonWritingCallee;

  export type PostgresNoExecutorAdapterOptions = PgOptions.PostgresNoExecutorAdapterOptions;

  export type PostgresNoUnboundedQueryFanoutOptions =
    PgOptions.PostgresNoUnboundedQueryFanoutOptions;

  export type PostgresPoolRequiresErrorListenerOptions =
    PgOptions.PostgresPoolRequiresErrorListenerOptions;

  export type PostgresTransactionFactory = PgOptions.PostgresTransactionFactory;

  export type PostgresTransactionEndHelper = PgOptions.PostgresTransactionEndHelper;

  export type PostgresNoExternalCallWhileHoldingClientOptions =
    PgOptions.PostgresNoExternalCallWhileHoldingClientOptions;

  export type PostgresNoPoolQueryWhileHoldingClientOptions =
    PgOptions.PostgresNoPoolQueryWhileHoldingClientOptions;

  export type PostgresNoCorrelatedSqlBuilderOptions =
    PgOptions.PostgresNoCorrelatedSqlBuilderOptions;

  export type TsNoConstAliasesOptions = Policy.TsNoConstAliasesOptions;
  export type TsNoExportRenamingOptions = Policy.TsNoExportRenamingOptions;

  export interface ReactNoNullishReactNodeOptions {
    unanalyzable?: RuleUnanalyzable;
  }

  export interface ReactNoUsePromiseResolveOptions extends Policy.ReactNoUsePromiseResolveOptions {}

  export interface NextjsNoManualScriptTagsOptions extends Policy.NextjsNoManualScriptTagsOptions {}

  export interface ServerRequireNullableFetchWrapperOptions
    extends Policy.ServerRequireNullableFetchWrapperOptions {}

  export type ForbiddenMemberChainMode = Policy.ForbiddenMemberChainMode;
  export type ForbiddenMemberChain = Policy.ForbiddenMemberChain;
  export type ForbiddenMemberChainsOptions = Policy.ForbiddenMemberChainsOptions;

  export type OptionLiteralValue = Policy.OptionLiteralValue;
  export type ForbiddenSiblingOption = Policy.ForbiddenSiblingOption;
  export type RequireOptionsOnImportedCallTarget = Policy.RequireOptionsOnImportedCallTarget;
  export type RequireOptionsOnImportedCallOptions = Policy.RequireOptionsOnImportedCallOptions;

  export type CatchReporterSelector = Policy.CatchReporterSelector;
  export type NoFixedStringCatchReportOptions = Policy.NoFixedStringCatchReportOptions;
}

export = plugin;
