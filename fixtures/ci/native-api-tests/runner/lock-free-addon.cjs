"use strict";

module.exports = {
  checkJson: () => Buffer.from("{}"),
  parsePostgresSqlJson: () => Buffer.from("{}"),
  postgresTableInventoryJson: () => Buffer.from("[]"),
  extractExecutedPostgresSqlJson: () => Buffer.from("{}"),
  postgresIdempotentInsertJson: () => Buffer.from("{}"),
  postgresRequireMatchesJson: () => Buffer.from("{}"),
  lockStatusJson: () => Buffer.from("{}"),
};
