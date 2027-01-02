const { assert, test, readFileSync, join, packageRoot } = require("./context");

test("Swift package base commands and Xcode config are exported", () => {
  const declarations = readFileSync(join(packageRoot, "swift-command-types.d.ts"), "utf8");
  const targets = readFileSync(join(packageRoot, "test-plan-result-types.d.ts"), "utf8");
  const barrel = readFileSync(join(packageRoot, "types.d.ts"), "utf8");
  assert.match(declarations, /export interface SwiftPackageBaseCommands \{/);
  assert.match(declarations, /export interface XcodeContainerConfig \{/);
  assert.match(declarations, /export interface XcodeConfig \{/);
  assert.match(declarations, /\[packageRoot: string\]: string\[\];/);
  assert.match(targets, /Swift uses \{@link SwiftPackageBaseCommands\} or `\["swift", "test"\]`\./);
  assert.match(barrel, /export \* from "\.\/swift-command-types";/);
});
