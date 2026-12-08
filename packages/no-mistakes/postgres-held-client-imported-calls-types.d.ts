export interface PostgresHeldClientImportedCallsTransactionHelper {
  module: string;
  export: string;
  /** Zero-based argument index of the inline callback that holds the client. */
  callbackArgument: number;
  /** Zero-based argument index of the pool that issued the held client. */
  poolArgument: number;
}

/** YAML options for the postgres-held-client-imported-calls rule. */
export interface PostgresHeldClientImportedCallsOptions {
  /** Transaction helpers whose inline callback holds a client from the passed pool. */
  transactionHelpers?: PostgresHeldClientImportedCallsTransactionHelper[];
  /** Additional module specifiers whose Pool export counts like "pg". */
  extraModules?: string[];
  /** Additional module specifiers treated as external calls while a client is held. */
  externalModules?: string[];
  /** Module specifiers removed from the external call list. */
  allowModules?: string[];
}
