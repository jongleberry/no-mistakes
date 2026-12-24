const { assert, test, readFileSync, join, packageRoot } = require("./context");

test("react usages names the files it could not read", () => {
  const declarations = readFileSync(join(packageRoot, "react-report-types.d.ts"), "utf8");
  assert.match(
    declarations,
    /export interface ReactUsagesReport \{[\s\S]*?incompleteFiles\?: QueryIncompleteFile\[\];/,
  );
});
