const { readdirSync } = require("node:fs");
const { fromMarkdown } = require("mdast-util-from-markdown");
const { parseDocument } = require("yaml");
const {
  assert,
  join,
  loadTypeScript,
  packageRoot,
  readFileSync,
  repositoryRoot,
  test,
} = require("./context");

function* examples(directory) {
  for (const page of readdirSync(directory)
    .filter((name) => name.endsWith(".md"))
    .sort()) {
    const markdown = fromMarkdown(readFileSync(join(directory, page), "utf8"));
    for (const block of markdown.children) {
      if (block.type !== "code" || !["yaml", "yml"].includes(block.lang)) continue;
      const doc = parseDocument(block.value);
      if (doc.errors.length) continue;
      const rules = doc.toJS()?.rules;
      if (!Array.isArray(rules)) continue;
      for (const application of rules) {
        if (application?.options && page === application.rule + ".md") {
          yield { ...application, location: page + " line " + block.position.start.line };
        }
      }
    }
  }
}

test("skill rule examples satisfy their exported TypeScript input types", () => {
  const ts = loadTypeScript();
  const options = {
    noEmit: true,
    strict: true,
    skipLibCheck: true,
    types: [],
    module: ts.ModuleKind.NodeNext,
  };
  const entry = join(packageRoot, "index.d.ts");
  const program = ts.createProgram([entry], options);
  const checker = program.getTypeChecker();
  const exports = checker.getExportsOfModule(
    checker.getSymbolAtLocation(program.getSourceFile(entry)),
  );
  // Only pair a rule with a public type that follows the rule's name.
  const types = new Map(exports.map((s) => [s.name.toLowerCase(), s.name]));
  const directory = join(repositoryRoot, "plugins/no-mistakes/skills/no-mistakes/references/rules");
  const lines = [];
  const locations = [];
  for (const example of examples(directory)) {
    const name = example.rule.replaceAll("-", "");
    const type = types.get(name + "ruleoptions") ?? types.get(name + "options");
    if (!type) continue;
    lines.push(
      "(" + JSON.stringify(example.options) + ') satisfies import("./index.js").' + type + ";",
    );
    locations.push(example.location);
  }
  assert.ok(lines.length > 0);
  const file = join(packageRoot, "rule-examples.mts");
  const host = ts.createCompilerHost(options);
  const read = host.readFile.bind(host);
  host.readFile = (path) => (path === file ? lines.join("\n") : read(path));
  const checked = ts.createProgram([file], options, host);
  const errors = ts.getPreEmitDiagnostics(checked).map((d) => {
    const line = d.file?.getLineAndCharacterOfPosition(d.start).line;
    return locations[line] + " " + ts.flattenDiagnosticMessageText(d.messageText, "\n");
  });
  assert.deepEqual(errors, []);
});
