const { assert, test, readFileSync, join, packageRoot } = require("./context");

test("string literal declarations cover the call and the analyzeProject report", () => {
  assert.match(
    readFileSync(join(packageRoot, "analyze-project-types.d.ts"), "utf8"),
    /type: "stringLiterals"; id\?: string \} & Omit<\s*BatchedJsonOptions<StringLiteralsOptions>,\s*"root"\s*>/,
  );
  assert.match(
    readFileSync(join(packageRoot, "string-literal-types.d.ts"), "utf8"),
    /options: WithInvocationOptions<StringLiteralsOptions & \{ format\?: "json" \}>,\n\): Promise<WithInvocationResult<StringLiteralsResult>>;/,
  );
  assert.match(
    readFileSync(join(packageRoot, "string-literal-types.d.ts"), "utf8"),
    /options: WithInvocationOptions<CompactJsonOptions<StringLiteralsOptions>>,\n\): Promise<WithInvocationResult<CompactStringLiteralsResult>>;/,
  );
});

test("the reason union holds exactly the reasons the query emits", () => {
  const queries = join(packageRoot, "../../crates/no-mistakes/src/codebase/queries");
  const source = readFileSync(join(queries, "file_facts.rs"), "utf8");
  const reasons = readFileSync(join(queries, "diagnostics/reason.rs"), "utf8");
  const names = new Map(
    [...reasons.matchAll(/(\w+) => "([^"]+)",/g)].map((match) => [match[1], match[2]]),
  );
  const pushes = source.match(/incomplete\.push\(/g);
  const emitted = [
    ...source.matchAll(/incomplete\.push\(\(\s*file(?:\.clone\(\))?,\s*Reason::(\w+)/g),
  ].map((match) => names.get(match[1]));
  // Every push names its reason as a variant, so none escapes the comparison.
  assert.equal(emitted.length, pushes.length);

  const declarations = readFileSync(join(packageRoot, "string-literal-types.d.ts"), "utf8");
  const union = declarations.match(/type StringLiteralsIncompleteReason =([^;]+);/)[1];
  const declared = [...union.matchAll(/"([^"]+)"/g)].map((match) => match[1]);
  assert.deepEqual([...new Set(emitted)].sort(), declared.sort());
  assert.match(declarations, /reason: StringLiteralsIncompleteReason;/);
  assert.match(declarations, /incompleteFiles: StringLiteralsIncompleteFile\[\];/);
});
