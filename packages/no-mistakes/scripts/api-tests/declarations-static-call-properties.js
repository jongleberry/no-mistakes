const { assert, test, readFileSync, join, packageRoot } = require("./context");

const queries = join(packageRoot, "../../crates/no-mistakes/src/codebase/queries");
const read = (path) => readFileSync(path, "utf8");

test("static call property declarations cover the call and the analyzeProject report", () => {
  assert.match(
    read(join(packageRoot, "analyze-project-types.d.ts")),
    /type: "staticCallProperties"; id\?: string \} & Omit<StaticCallPropertiesOptions, "root">/,
  );
  assert.match(
    read(join(packageRoot, "static-call-property-types.d.ts")),
    /options: WithInvocationOptions<StaticCallPropertiesOptions>,\n\): Promise<WithInvocationResult<StaticCallPropertiesResult>>;/,
  );
});

test("the reason union holds exactly the reasons the static call query emits", () => {
  const matching = read(join(queries, "static_call_properties/matching.rs"));
  // Every kebab-case literal in the matcher is a reason.
  const emitted = [...matching.matchAll(/"([a-z]+(?:-[a-z]+)*)"/g)].map((match) => match[1]);
  const declarations = read(join(packageRoot, "static-call-property-types.d.ts"));
  const union = declarations.match(/type StaticCallPropertiesReason =([^;]+);/)[1];
  const declared = [...union.matchAll(/"([^"]+)"/g)].map((match) => match[1]);
  assert.deepEqual([...new Set(emitted)].sort(), declared.sort());
});

test("both named-file queries declare the same incomplete reasons", () => {
  const union = (file, name) =>
    read(join(packageRoot, file))
      .match(new RegExp(`type ${name} =([^;]+);`))[1]
      .replace(/\s/g, "");
  assert.equal(
    union("static-call-property-types.d.ts", "StaticCallPropertiesIncompleteReason"),
    union("string-literal-types.d.ts", "StringLiteralsIncompleteReason"),
  );
});
