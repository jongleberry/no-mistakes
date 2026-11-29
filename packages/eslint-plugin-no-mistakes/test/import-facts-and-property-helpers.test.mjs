import { readFileSync } from "node:fs";
import { dirname, resolve } from "node:path";
import tsParser from "@typescript-eslint/parser";
import { Linter } from "eslint";
import { describe, expect, it } from "vitest";
import { __dirname, fixture, lint, messages, require } from "./helpers.mjs";
import { pluginFindings, snapshotCases, snapshotDocument } from "./diagnostic-snapshot.mjs";

const {
  matchesRuntimeImport,
  resolveImportedValue,
} = require("../src/rules/configured-runtime-import.js");
const {
  literalString,
  memberPropertyName,
  patternExport,
  propertyName,
} = require("../src/rules/ast-property-name.js");

const rulesDir = resolve(__dirname, "../src/rules");

function probeConfiguredRuntime(code) {
  const results = {};
  const matches = {};
  const selector = { source: "@app/cache", imported: "cache" };
  const linter = new Linter({ configType: "flat" });
  linter.verify(
    code,
    {
      files: ["**/*.ts"],
      languageOptions: { ecmaVersion: 2024, sourceType: "module", parser: tsParser },
      plugins: {
        probe: {
          rules: {
            collect: {
              create(context) {
                return {
                  "VariableDeclarator[id.name='probes'] > ObjectExpression > Property"(node) {
                    const key = node.key.name;
                    results[key] = resolveImportedValue(node.value, context);
                    matches[key] = matchesRuntimeImport(node.value, selector, context);
                  },
                };
              },
            },
          },
        },
      },
      rules: { "probe/collect": "error" },
    },
    { filename: "configured-runtime-unresolved.ts" },
  );
  return { results, matches };
}

function parseRequireCalls(filePath) {
  const source = readFileSync(filePath, "utf8");
  const ast = tsParser.parse(source, { ecmaVersion: 2024, sourceType: "script" });
  const topLevel = [];
  const nested = [];

  function walk(node, depth) {
    if (!node || typeof node !== "object") return;
    if (
      node.type === "CallExpression" &&
      node.callee?.type === "Identifier" &&
      node.callee.name === "require" &&
      node.arguments[0]?.type === "Literal" &&
      typeof node.arguments[0].value === "string"
    ) {
      const target = node.arguments[0].value;
      if (depth === 0) topLevel.push(target);
      else nested.push(target);
    }
    const nextDepth =
      node.type === "FunctionDeclaration" ||
      node.type === "FunctionExpression" ||
      node.type === "ArrowFunctionExpression"
        ? depth + 1
        : depth;
    for (const [key, value] of Object.entries(node)) {
      if (key === "parent") continue;
      if (Array.isArray(value)) {
        for (const item of value) walk(item, nextDepth);
      } else if (value?.type) {
        walk(value, nextDepth);
      }
    }
  }

  walk(ast, 0);
  return { topLevel, nested };
}

function localDeps(filePath) {
  const { topLevel, nested } = parseRequireCalls(filePath);
  const all = [...topLevel, ...nested].filter((spec) => spec.startsWith("."));
  return all.map((spec) => resolve(dirname(filePath), spec.endsWith(".js") ? spec : `${spec}.js`));
}

describe("unified ESLint import facts (#4781)", () => {
  it("distinguishes unresolved imports from non-imports and type-only bindings", () => {
    const code = fixture("import-facts-unresolved/configured-runtime-unresolved.ts");
    const { results, matches } = probeConfiguredRuntime(code);

    expect(results.dynamicRequire).toEqual({ unresolved: true });
    expect(results.reassignedCache).toEqual({ unresolved: true });
    expect(results.dynamicMember).toEqual({ unresolved: true });
    expect(matches.dynamicRequire).toBe(false);
    expect(matches.reassignedCache).toBe(false);
    expect(matches.dynamicMember).toBe(false);

    expect(results.bareNamespace).toBeNull();
    expect(results.typeOnly).toBeNull();
    expect(results.nonImport).toBeNull();
    expect(results.nestedNamed).toBeNull();
    expect(results.sequenceExpr).toEqual({
      source: "@app/cache",
      imported: "cache",
      names: ["cache"],
    });

    expect(results.defaultMember).toEqual({
      source: "@app/cache",
      imported: "default",
      names: ["default"],
    });
    expect(results.defaultImport).toEqual({
      source: "@app/cache",
      imported: "default",
      names: ["defaultCache", "default"],
    });
    expect(results.namedImport).toEqual({
      source: "@app/cache",
      imported: "cache",
      names: ["cache"],
    });
    expect(results.cjsModule).toEqual({ source: "@app/cache", imported: "default" });
    expect(matches.namedImport).toBe(true);
    expect(matches.defaultImport).toBe(false);
  });

  it("keeps configured runtime rules quiet on unresolved bindings", () => {
    const code = fixture("import-facts-unresolved/runtime-rules-unresolved.ts");
    expect(
      messages(
        code,
        "no-consecutive-unbatched-reads",
        { imports: [{ source: "@app/cache", imported: "cache" }], readMethods: ["get"] },
        "runtime-rules-unresolved.ts",
      ),
    ).toEqual([]);
    expect(
      messages(
        code,
        "require-options-on-imported-call",
        {
          targets: [
            {
              sourceSpecifierPatterns: ["@example/transport"],
              calleeNamePatterns: ["send"],
              optionsPosition: 2,
              requiredProperties: ["agent"],
              allowedValueCallees: { agent: ["approvedAgent"] },
            },
          ],
        },
        "runtime-rules-unresolved.ts",
      ),
    ).toEqual([]);
    expect(
      messages(
        code,
        "async-call-disposition",
        { targets: [{ sourceSpecifierPatterns: ["@example/jobs"], calleeNamePatterns: ["run"] }] },
        "runtime-rules-unresolved.ts",
      ),
    ).toEqual(["disposition", "disposition"]);
    expect(
      messages(
        fixture("import-facts-unresolved/registration-unresolved.ts"),
        "require-top-level-registration",
        { registrar: { source: "@app/lifecycle", imported: "register" }, callback: "onStop" },
        "registration-unresolved.ts",
      ),
    ).toEqual(["registration"]);
  });

  it("reports unanalyzable for non-static require and reassigned bindings when mode is finding", () => {
    const code = fixture("import-facts-unresolved/react-use-unresolved.tsx");
    const finding = lint(
      code,
      { "no-mistakes/react-no-use-promise-resolve": ["error", { unanalyzable: "finding" }] },
      "react-use-unresolved.tsx",
    ).map((item) => item.messageId);
    expect(finding).toEqual(["unanalyzable", "unanalyzable"]);

    const ignored = lint(
      code,
      { "no-mistakes/react-no-use-promise-resolve": ["error", { unanalyzable: "ignore" }] },
      "react-use-unresolved.tsx",
    ).map((item) => item.messageId);
    expect(ignored).toEqual([]);
  });

  it("snapshots wider importFact matching for aliases, sequences, direct require, and immutable var/let", async () => {
    const readOptions = {
      imports: [
        { source: "@app/cache", imported: "cache" },
        { source: "@app/cache", imported: "default" },
        { source: "@app/other-cache", imported: "default" },
      ],
      readMethods: ["get"],
    };
    const callOptions = {
      targets: [
        {
          sourceSpecifierPatterns: ["@example/transport"],
          calleeNamePatterns: ["send"],
          optionsPosition: 2,
          requiredProperties: ["agent"],
          allowedValueCallees: { agent: ["approvedAgent"] },
        },
      ],
    };
    const dispositionOptions = {
      targets: [{ sourceSpecifierPatterns: ["@example/jobs"], calleeNamePatterns: ["run"] }],
    };
    const namedReg = {
      registrar: { source: "@app/lifecycle", imported: "register" },
      callback: "onStop",
    };
    const defaultReg = {
      registrar: { source: "@app/lifecycle", imported: "default" },
      callback: "onStop",
    };

    const entries = [
      {
        name: "unbatched-reads",
        file: "wider-unbatched-reads.ts",
        rule: "no-consecutive-unbatched-reads",
        options: readOptions,
      },
      {
        name: "imported-call-values",
        file: "wider-imported-call-values.ts",
        rule: "require-options-on-imported-call",
        options: callOptions,
      },
      {
        name: "async-disposition-observers",
        file: "wider-async-disposition.ts",
        rule: "async-call-disposition",
        options: dispositionOptions,
      },
      {
        name: "registration-alias",
        file: "wider-registration-alias.ts",
        rule: "require-top-level-registration",
        options: namedReg,
      },
      {
        name: "registration-let",
        file: "wider-registration-let.ts",
        rule: "require-top-level-registration",
        options: namedReg,
      },
      {
        name: "registration-seq",
        file: "wider-registration-seq.ts",
        rule: "require-top-level-registration",
        options: namedReg,
      },
      {
        name: "registration-direct-require",
        file: "wider-registration-direct-require.ts",
        rule: "require-top-level-registration",
        options: defaultReg,
      },
    ].map((entry) => ({
      ...entry,
      findings: pluginFindings(
        fixture(`import-facts-unresolved/${entry.file}`),
        entry.rule,
        entry.options,
        entry.file,
      ),
    }));

    await expect(snapshotDocument({ cases: snapshotCases(entries) })).toMatchFileSnapshot(
      "snapshots/import-facts-wider-matching.snap",
    );
  });

  it("snapshots no-vitest-sequential sequence-wrapped const initializers", async () => {
    const file = "vitest-sequential-unresolved.test.js";
    const code = fixture(`import-facts-unresolved/${file}`);
    const entries = [
      {
        name: "finding-mode",
        file,
        rule: "no-vitest-sequential",
        options: { unanalyzable: "finding" },
        findings: pluginFindings(code, "no-vitest-sequential", { unanalyzable: "finding" }, file),
      },
      {
        name: "ignore-mode",
        file,
        rule: "no-vitest-sequential",
        options: { unanalyzable: "ignore" },
        findings: pluginFindings(code, "no-vitest-sequential", { unanalyzable: "ignore" }, file),
      },
    ];
    await expect(snapshotDocument({ cases: snapshotCases(entries) })).toMatchFileSnapshot(
      "snapshots/no-vitest-sequential-sequence-unresolved.snap",
    );
  });
});

describe("shared property helpers leaf module (#4784)", () => {
  it("resolves literal strings, property names, members, and flat pattern exports", () => {
    expect(literalString(null)).toBeNull();
    expect(literalString({ type: "Literal", value: "foo" })).toBe("foo");
    expect(
      literalString({
        type: "TemplateLiteral",
        expressions: [],
        quasis: [{ value: { cooked: "bar", raw: "bar" } }],
      }),
    ).toBe("bar");
    expect(propertyName({ type: "Literal", value: 0 })).toBe("0");
    expect(propertyName({ type: "PrivateIdentifier", name: "secret" })).toBe("secret");
    expect(
      memberPropertyName({
        type: "MemberExpression",
        computed: true,
        property: { type: "Identifier", name: "dynamicKey" },
      }),
    ).toBeNull();
    expect(
      memberPropertyName({
        type: "MemberExpression",
        computed: false,
        property: { type: "Identifier", name: "mock" },
      }),
    ).toBe("mock");
    expect(patternExport(null, "x")).toBeUndefined();
    expect(
      patternExport(
        {
          type: "ObjectPattern",
          properties: [
            {
              type: "Property",
              computed: true,
              key: { type: "Identifier", name: "dyn" },
              value: { type: "Identifier", name: "x" },
            },
          ],
        },
        "x",
      ),
    ).toBeNull();
    expect(
      patternExport(
        {
          type: "ObjectPattern",
          properties: [
            {
              type: "Property",
              computed: false,
              key: { type: "Identifier", name: "nested" },
              value: {
                type: "ObjectPattern",
                properties: [
                  {
                    type: "Property",
                    computed: false,
                    key: { type: "Identifier", name: "inner" },
                    value: { type: "Identifier", name: "inner" },
                  },
                ],
              },
            },
          ],
        },
        "inner",
      ),
    ).toBeUndefined();
  });

  it("loads ast-property-name and async-target helpers at top level with no require cycles", () => {
    const leafPath = resolve(rulesDir, "ast-property-name.js");
    const leafReqs = parseRequireCalls(leafPath);
    expect(leafReqs.nested).toEqual([]);
    expect(leafReqs.topLevel).toEqual(["./async-ast"]);

    for (const file of [
      "module-mock-framework.js",
      "module-mock-framework-opaque.js",
      "module-load.js",
    ]) {
      const reqs = parseRequireCalls(resolve(rulesDir, file));
      expect(reqs.nested, `${file} should have no lazy require()`).toEqual([]);
    }

    expect(parseRequireCalls(resolve(rulesDir, "module-mock-framework.js")).topLevel).toContain(
      "./ast-property-name",
    );
    expect(parseRequireCalls(resolve(rulesDir, "module-load.js")).topLevel).toContain(
      "./ast-property-name",
    );
    expect(
      parseRequireCalls(resolve(rulesDir, "no-vitest-sequential-require.js")).topLevel,
    ).toContain("./ast-property-name");
    expect(parseRequireCalls(resolve(rulesDir, "configured-runtime-import.js")).topLevel).toContain(
      "./import-resolution",
    );

    const entryFiles = [
      "ast-property-name.js",
      "logical-call.js",
      "async-target-bindings.js",
      "async-target-sources.js",
      "module-mock-framework.js",
      "module-mock-framework-opaque.js",
      "module-mock-helpers.js",
      "module-load.js",
    ].map((file) => resolve(rulesDir, file));

    const visiting = new Set();
    const visited = new Set();
    function checkAcyclic(file) {
      if (visited.has(file)) return;
      expect(visiting.has(file), `cycle involving ${file}`).toBe(false);
      visiting.add(file);
      for (const dep of localDeps(file)) checkAcyclic(dep);
      visiting.delete(file);
      visited.add(file);
    }
    for (const file of entryFiles) checkAcyclic(file);
  });
});
