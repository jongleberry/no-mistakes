export type PostgresNoExecutorAdapterMode = "all" | "forwarding-only";

export type PostgresUnanalyzable = "advise" | "report" | "ignore";

export interface PostgresExecutorOptions {
  importSpecifier?: string;
  executorNames?: string[];
  executorFactoryNames?: string[];
  executorTypeNames?: string[];
  /** Each name selects an exact export or dotted member path such as sql.unsafe. */
  trustedSqlTags?: { module: string; name: string }[];
  unanalyzable?: PostgresUnanalyzable;
}

export interface PostgresNoManualTransactionOptions extends PostgresExecutorOptions {
  owners?: string[];
  taggedExecutorNames?: string[];
  rawQueryMethods?: string[];
  transactionHelper?: string;
}

export type NoUnboundedDrainLoopOptions = PostgresExecutorOptions;

export interface PostgresNonWritingCallee {
  module: string;
  export: string;
}

export interface PostgresNoExecutorAdapterOptions {
  importSpecifier?: string;
  executorNames?: string[];
  executorFactoryNames?: string[];
  executorTypeNames?: string[];
  /** Each name selects an exact export or dotted member path such as sql.unsafe. */
  trustedSqlTags?: { module: string; name: string }[];
  mode?: PostgresNoExecutorAdapterMode;
  nonWritingCallees?: PostgresNonWritingCallee[];
  unanalyzable?: PostgresUnanalyzable;
}

export interface PostgresNoUnboundedQueryFanoutOptions extends PostgresExecutorOptions {
  chunkFunctionNames?: string[];
  transactionCallbackNames?: string[];
}

export interface PostgresPoolRequiresErrorListenerOptions {
  extraModules?: string[];
  unanalyzable?: PostgresUnanalyzable;
}

export interface PostgresNoCorrelatedSqlBuilderOptions {
  builderMethods?: string[];
  fluentMethods?: string[];
  tagNames?: string[];
}

export interface PostgresTransactionFactory {
  module: string;
  export: string;
  endMethods?: string[];
  poolArgument?: number;
  /** Accepted so one configuration serves the CLI rules; this rule ignores it. */
  rollbackOnDispose?: boolean;
  /** Accepted so one configuration serves the CLI rules; this rule ignores it. */
  clientProperty?: string;
}

export interface PostgresTransactionEndHelper {
  module: string;
  export: string;
  transactionArgument?: number;
}

export interface PostgresNoExternalCallWhileHoldingClientOptions {
  allowModules?: string[];
  allowReceivers?: string[];
  checkoutHelpers?: string[];
  extraModules?: string[];
  externalModules?: string[];
  poolFactories?: string[];
  transactionEndHelpers?: PostgresTransactionEndHelper[];
  transactionFactories?: PostgresTransactionFactory[];
  transactionHelpers?: string[];
}

export interface PostgresNoPoolQueryWhileHoldingClientOptions {
  checkoutHelpers?: string[];
  extraModules?: string[];
  poolFactories?: string[];
  transactionHelpers?: string[];
}
