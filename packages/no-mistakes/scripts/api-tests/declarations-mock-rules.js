const { assert, test, readFileSync, join, packageRoot } = require("./context");

test("mock rule selectors expose named projects for each supported runner", () => {
  const types = readFileSync(join(packageRoot, "mock-rule-types.d.ts"), "utf8");
  assert.match(types, /export interface MockRuleTestTargets/);
  for (const runner of ["bun", "vitest", "playwright"]) {
    assert.ok(types.includes(`${runner}?: string[];`));
  }
  assert.match(
    readFileSync(join(packageRoot, "types.d.ts"), "utf8"),
    /export type \* from "\.\/mock-rule-types";/,
  );
});
