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

test("the reason union holds exactly the reasons the query emits", () => {
  const source = readFileSync(
    join(
      packageRoot,
      "../../crates/no-mistakes/src/codebase/queries/string_literals/prepared.rs",
    ),
    "utf8",
  );
  const pushes = source.match(/incomplete\.push\(/g);
  const emitted = [
    ...source.matchAll(/incomplete\.push\(\(\s*file(?:\.clone\(\))?,\s*"([^"]+)"/g),
  ].map((match) => match[1]);
  // Every push names its reason as a literal, so none escapes the comparison.
  assert.equal(emitted.length, pushes.length);

  const declarations = readFileSync(join(packageRoot, "string-literal-types.d.ts"), "utf8");
  const union = declarations.match(/type StringLiteralsIncompleteReason =([^;]+);/)[1];
  const declared = [...union.matchAll(/"([^"]+)"/g)].map((match) => match[1]);
  assert.deepEqual([...new Set(emitted)].sort(), declared.sort());
  assert.match(declarations, /reason: StringLiteralsIncompleteReason;/);
  assert.match(declarations, /incompleteFiles: StringLiteralsIncompleteFile\[\];/);
});
