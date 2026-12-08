import type {
  PostgresHeldClientImportedCallsOptions,
  PostgresHeldClientImportedCallsTransactionHelper,
} from "no-mistakes";

const helper: PostgresHeldClientImportedCallsTransactionHelper = {
  module: "src/tx.ts",
  export: "withTransaction",
  poolArgument: 0,
  callbackArgument: 1,
};

export const options: PostgresHeldClientImportedCallsOptions = {
  transactionHelpers: [helper],
  extraModules: ["@example/pg"],
  externalModules: ["@example/metrics"],
  allowModules: ["openai"],
};

export const minimalOptions: PostgresHeldClientImportedCallsOptions = {};
