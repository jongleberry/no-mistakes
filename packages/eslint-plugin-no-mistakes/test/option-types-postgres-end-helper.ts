import type {
  PostgresNoExternalCallWhileHoldingClientOptions,
  PostgresTransactionEndHelper,
} from "../src/index.js";
import type pluginRequire = require("../src/index.js");

export const transactionEndHelper: PostgresTransactionEndHelper = {
  module: "./finalize",
  export: "finalize",
  transactionArgument: 1,
};
export const endHelperOptions: PostgresNoExternalCallWhileHoldingClientOptions = {
  transactionEndHelpers: [transactionEndHelper],
};
export const defaultEndHelperOptions: pluginRequire.PostgresNoExternalCallWhileHoldingClientOptions =
  {};
export const invalidEndHelperOptions: PostgresNoExternalCallWhileHoldingClientOptions = {
  transactionEndHelpers: [
    // @ts-expect-error Exact import identities require an export name.
    { module: "./finalize" },
  ],
};
