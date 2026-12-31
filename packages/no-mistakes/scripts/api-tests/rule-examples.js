const { readdirSync } = require("node:fs");
const { fromMarkdown } = require("mdast-util-from-markdown");
const { parseDocument } = require("yaml");
const {
  assert,
  createCachedCompilerHost,
  join,
  loadTypeScript,
  packageRoot,
  readFileSync,
  repositoryRoot,
  test,
} = require("./context");

function resolveRuleOptionType(types, rule) {
  const name = rule.replaceAll("-", "");
  return types.get(name + "ruleoptions") ?? types.get(name + "options");
}

function* extractExamplesFromMarkdown(page, source) {
  const rule = page.slice(0, -3);
  const markdown = fromMarkdown(source);
  for (const block of markdown.children) {
    if (block.type !== "code" || !["yaml", "yml"].includes(block.lang)) continue;
    const doc = parseDocument(block.value);
    if (doc.errors.length) continue;
    const rules = doc.toJS()?.rules;
    if (!Array.isArray(rules)) continue;
    for (const application of rules) {
      if (application?.options && application.rule === rule) {
        yield { ...application, location: page + " line " + block.position.start.line };
      }
    }
  }
}

function createRuleTypeContext() {
  const ts = loadTypeScript();
  const options = {
    noEmit: true,
    strict: true,
    skipLibCheck: true,
    types: [],
    target: ts.ScriptTarget.ESNext,
    module: ts.ModuleKind.NodeNext,
    lib: ["lib.es2015.d.ts"],
  };
  const entry = join(packageRoot, "index.d.ts");
  const file = join(packageRoot, "rule-examples.mts");
  const host = createCachedCompilerHost(ts, options);
  const originalFileExists = host.fileExists.bind(host);
  const originalReadFile = host.readFile.bind(host);
  const originalGetSourceFile = host.getSourceFile.bind(host);
  let virtualSource = null;

  host.fileExists = (path) => (path === file && virtualSource !== null) || originalFileExists(path);
  host.readFile = (path) =>
    path === file && virtualSource !== null ? virtualSource : originalReadFile(path);
  host.getSourceFile = (fileName, languageVersionOrOptions, ...rest) => {
    if (fileName === file && virtualSource !== null) {
      return ts.createSourceFile(fileName, virtualSource, languageVersionOrOptions);
    }
    return originalGetSourceFile(fileName, languageVersionOrOptions, ...rest);
  };

  const program = ts.createProgram([entry], options, host);
  const checker = program.getTypeChecker();
  const exports = checker.getExportsOfModule(
    checker.getSymbolAtLocation(program.getSourceFile(entry)),
  );
  // Only pair a rule with a public type that follows the rule's name.
  const types = new Map(exports.map((s) => [s.name.toLowerCase(), s.name]));

  function checkExamples(entries) {
    const lines = [];
    const locations = [];
    for (const example of entries) {
      const type = resolveRuleOptionType(types, example.rule);
      if (!type) continue;
      lines.push(
        "(" + JSON.stringify(example.options) + ') satisfies import("./index.js").' + type + ";",
      );
      locations.push(example.location);
    }
    assert.ok(lines.length > 0);
    virtualSource = lines.join("\n");
    try {
      const checked = ts.createProgram([file], options, host, program);
      const examplesFile = checked.getSourceFile(file);
      assert.ok(examplesFile);
      return ts.getPreEmitDiagnostics(checked, examplesFile).map((d) => {
        const location =
          d.file === examplesFile && d.start !== undefined
            ? locations[examplesFile.getLineAndCharacterOfPosition(d.start).line]
            : (d.file?.fileName ?? "global");
        return location + " " + ts.flattenDiagnosticMessageText(d.messageText, "\n");
      });
    } finally {
      virtualSource = null;
    }
  }

  return { types, checkExamples };
}

test("skill rule examples satisfy their exported TypeScript input types", () => {
  const { types, checkExamples } = createRuleTypeContext();
  const directory = join(repositoryRoot, "plugins/no-mistakes/skills/no-mistakes/references/rules");
  const matched = [];
  for (const page of readdirSync(directory)
    .filter((name) => name.endsWith(".md"))
    .sort()) {
    if (!resolveRuleOptionType(types, page.slice(0, -3))) continue;
    matched.push(...extractExamplesFromMarkdown(page, readFileSync(join(directory, page), "utf8")));
  }
  assert.deepEqual(checkExamples(matched), []);
});

test("invalid skill rule examples fail with their page and line", () => {
  const { checkExamples } = createRuleTypeContext();
  const markdown = [
    "# `complexity`",
    "",
    "```yaml",
    "version: 2",
    "rules:",
    "  - rule: complexity",
    "    scope: repository",
    "    options:",
    "      notARealOption: true",
    "```",
  ].join("\n");
  const errors = checkExamples(extractExamplesFromMarkdown("complexity.md", markdown));
  assert.equal(errors.length, 1);
  assert.ok(errors[0].startsWith("complexity.md line 3 "), errors[0]);
  assert.ok(errors[0].includes("notARealOption"), errors[0]);
});
