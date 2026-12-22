import { test as nodeTest } from "node:test";
import { DatabaseSync } from "node:sqlite";

export { test as reexportedNodeTest } from "node:test";

export async function loadNodeOnlyBuiltins() {
  const cjsNodeTest = require("node:test");
  const dynNodeSqlite = await import("node:sqlite");
  return [nodeTest, DatabaseSync, cjsNodeTest, dynNodeSqlite];
}
