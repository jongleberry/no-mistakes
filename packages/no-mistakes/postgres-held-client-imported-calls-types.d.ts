export interface PostgresHeldClientImportedCallsTransactionHelper {
  module: string;
  export: string;
  /** Zero-based argument index of the inline callback that holds the client. */
  callbackArgument: number;
  /** Optional zero-based argument index of the pool that issued the held client. */
  poolArgument?: number;
}

export interface PostgresHeldClientImportedCallsTransactionFactory {
  module: string;
  export: string;
  /** Optional zero-based argument index of the pool that issued the held client. */
  poolArgument?: number;
  /** Non-empty name shared by factories with the same default pool. */
  pool?: string;
  /** Method names that end the hold when awaited. Defaults to ["commit", "rollback"]. */
  endMethods?: string[];
  /**
   * Disposing the handle (`await using` scope exit) rolls back. Read by
   * postgres-explain-write-rollback. Defaults to false.
   */
  rollbackOnDispose?: boolean;
  /**
   * Handle property that holds its underlying client. Read by
   * postgres-explain-write-rollback.
   */
  clientProperty?: string;
}

/**
 * YAML options for the postgres-held-client-imported-calls rule.
 * Calls on a held path follow each known implementation of an instance method.
 * Ambiguous factory calls do not prove a single pool identity.
 */
export interface PostgresHeldClientImportedCallsOptions {
  poolConstructors?: string[];
  globalPools?: string[];
  checkoutMethods?: string[];
  transactionMethods?: string[];
  rawQueryMethods?: string[];
  /** Transaction helpers whose inline callback holds a client. */
  transactionHelpers?: PostgresHeldClientImportedCallsTransactionHelper[];
  /** Transaction factories that return a held transaction handle. */
  transactionFactories?: PostgresHeldClientImportedCallsTransactionFactory[];
  /** Additional module specifiers whose Pool export counts like "pg". */
  extraModules?: string[];
  /** Additional module specifiers treated as external calls while a client is held. */
  externalModules?: string[];
  /** Module specifiers removed from the external call list. */
  allowModules?: string[];
}
