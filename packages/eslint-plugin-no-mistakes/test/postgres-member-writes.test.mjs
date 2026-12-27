import { resolve } from "node:path";
import ts from "typescript";
import { expect, it } from "vitest";
import { tsLiteralSql } from "../src/rules/postgres-no-executor-adapter-sql.js";
import { __dirname } from "./helpers.mjs";

it("checks typed member tags against import identity and property writes", () => {
  const file = resolve(
    __dirname,
    "../../../test-cases/eslint-snippets/fixture/postgres-cursor-call-contract/member-tag.js",
  );
  const program = ts.createProgram([file], { allowJs: true, noLib: true, noResolve: true });
  const checker = program.getTypeChecker();
  const options = {
    trustedSqlTags: [
      "sql.unsafe",
      "sql.tools.unsafe",
      "sql.replaced",
      "sql.changed",
      "sql.extra.unsafe",
    ].map((name) => ({
      module: "@example/db",
      name,
    })),
  };
  const trusted = [];
  function visit(node) {
    if (ts.isTaggedTemplateExpression(node)) {
      trusted.push(tsLiteralSql(node, checker, ts, options, () => false, program));
    }
    ts.forEachChild(node, visit);
  }
  visit(program.getSourceFile(file));
  expect(trusted).toEqual([true, false, false, false, false, false, false, false]);
});
