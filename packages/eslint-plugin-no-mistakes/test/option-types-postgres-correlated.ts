import type { PostgresNoCorrelatedSqlBuilderOptions } from "../src/index.js";
import type pluginRequire = require("../src/index.js");

export const correlatedSqlBuilderOptions: PostgresNoCorrelatedSqlBuilderOptions = {
  builderMethods: ["append"],
  fluentMethods: ["append", "where"],
  tagNames: ["sql"],
};
export const defaultCorrelatedSqlBuilderOptions: pluginRequire.PostgresNoCorrelatedSqlBuilderOptions =
  {};
export const invalidCorrelatedSqlBuilderOptions: PostgresNoCorrelatedSqlBuilderOptions = {
  // @ts-expect-error Fluent method names must be strings.
  fluentMethods: [1],
};

export const manualTransaction: pluginRequire.PostgresNoManualTransactionOptions = {
  importSpecifier: "@example/driver",
  taggedExecutorNames: ["sql"],
  rawQueryMethods: ["unsafe"],
  transactionHelper: "sql.begin",
};
