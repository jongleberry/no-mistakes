const { assert, test, readFileSync, join, packageRoot } = require("./context");

test("test-no-skips options expose allow kinds and are re-exported", () => {
  const types = readFileSync(join(packageRoot, "test-no-skips-types.d.ts"), "utf8");
  assert.match(
    types,
    /export type TestNoSkipsAllowKind = "ignore" \| "skip" \| "conditional" \| "disabled";/,
  );
  assert.match(types, /export interface TestNoSkipsOptions [^}]*pythonTestBases\?: string\[\];/);
  assert.match(
    types,
    /export interface TestNoDuplicateBodiesOptions [^}]*pythonTestBases\?: string\[\];/,
  );
  assert.match(types, /allow\?: TestNoSkipsAllowKind\[\];/);
  assert.match(types, /unanalyzable\?: Unanalyzable;/);
  assert.match(
    readFileSync(join(packageRoot, "types.d.ts"), "utf8"),
    /export type \* from "\.\/test-no-skips-types";/,
  );
});
