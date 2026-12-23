const { assert, test, readFileSync, join, packageRoot } = require("./context");

test("string literal declarations cover the call and the analyzeProject report", () => {
  assert.match(
    readFileSync(join(packageRoot, "analyze-project-types.d.ts"), "utf8"),
    /type: "stringLiterals"; id\?: string \} & Omit<StringLiteralsOptions, "root">/,
  );
  assert.match(
    readFileSync(join(packageRoot, "string-literal-types.d.ts"), "utf8"),
    /options: WithInvocationOptions<StringLiteralsOptions>,\n\): Promise<WithInvocationResult<StringLiteralsResult>>;/,
  );
});
