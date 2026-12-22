import { test as nodeTest } from "node:test";
import { spec as nodeTestSpecReporter } from "node:test/reporters";
import { DatabaseSync } from "node:sqlite";

export { test as reexportedNodeTest } from "node:test";

export async function loadNodeOnlyBuiltins() {
  const cjsNodeTest = require("node:test");
  const dynNodeSqlite = await import("node:sqlite");
  return [nodeTest, nodeTestSpecReporter, DatabaseSync, cjsNodeTest, dynNodeSqlite];
}
