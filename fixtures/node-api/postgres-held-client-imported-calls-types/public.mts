import type {
  PostgresHeldClientImportedCallsOptions,
  PostgresHeldClientImportedCallsTransactionFactory,
  PostgresHeldClientImportedCallsTransactionHelper,
} from "no-mistakes";

const helper: PostgresHeldClientImportedCallsTransactionHelper = {
  module: "src/tx.ts",
  export: "withTransaction",
  poolArgument: 0,
  callbackArgument: 1,
};

const poolOwningHelper: PostgresHeldClientImportedCallsTransactionHelper = {
  module: "src/db.ts",
  export: "runWithTransaction",
  callbackArgument: 1,
};

const defaultFactory: PostgresHeldClientImportedCallsTransactionFactory = {
  module: "src/db.ts",
  export: "beginTransaction",
  pool: "primary",
};

const customFactory: PostgresHeldClientImportedCallsTransactionFactory = {
  module: "@example/db",
  export: "startTx",
  poolArgument: 0,
  endMethods: ["finish", "abort"],
};

export const options: PostgresHeldClientImportedCallsOptions = {
  transactionHelpers: [helper, poolOwningHelper],
  transactionFactories: [defaultFactory, customFactory],
  extraModules: ["@example/pg"],
  externalModules: ["@example/metrics"],
  allowModules: ["openai"],
};

export const minimalOptions: PostgresHeldClientImportedCallsOptions = {};
