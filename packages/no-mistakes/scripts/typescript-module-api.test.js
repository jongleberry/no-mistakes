const assert = require("node:assert/strict");
const test = globalThis.test || require("node:test").test;
const { readFileSync } = require("node:fs");
const { resolve } = require("node:path");
const compiled = process.env.NO_MISTAKES_TEST_NAPI_ADDON_PATH?.endsWith(".node");
const root = resolve(__dirname, "../../../fixtures/typescript-module-facts");

test(
  "compiled CJS and ESM expose source-local binding/import facts",
  { skip: !compiled },
  async () => {
    const cjs = require("../index.js");
    const esm = await import("../index.mjs");
    for (const api of [cjs, esm]) {
      const promise = api.analyzeTypeScriptModules({ root, files: ["bindings.ts", "bindings.ts"] });
      assert.ok(promise instanceof Promise);
      const { modules } = await promise;
      assert.equal(modules.length, 1);
      const module = modules[0];
      assert.equal(module.fileName, resolve(root, "bindings.ts"));
      assert.equal(module.complete, true, JSON.stringify(module.diagnostics));
      assert.equal(module.imports.length, 4);
      assert.deepEqual(
        module.imports[0].bindings.map((binding) => [binding.kind, binding.typeOnly]),
        [
          ["default", false],
          ["named", false],
          ["named", true],
          ["named", false],
        ],
      );
      assert.equal(module.imports[1].typeOnly, true);
      assert.equal(module.imports[2].bindings[0].kind, "namespace");
      assert.equal(module.imports[3].bindings.length, 0);
      assert.ok(
        module.exports.some(
          (entry) => entry.local === "*" && entry.exported === "*" && !entry.typeOnly,
        ),
      );
      assert.ok(module.exports.some((entry) => entry.exported === "forwardedNamespace"));
      assert.ok(
        module.exports.some((entry) => entry.exported === "ForwardedShape" && entry.typeOnly),
      );
      assert.ok(
        module.exports.some((entry) => entry.local === "local" && entry.exported === "default"),
      );
      assert.deepEqual(
        module.loads.map((load) => [load.kind, load.specifier]),
        [
          ["dynamicImport", "./literal"],
          ["require", "./required"],
        ],
      );
      const alias = module.bindings.find((binding) => binding.imported && binding.name === "alias");
      assert.equal(alias.runtime, true);
      assert.ok(alias.references.some((reference) => reference.runtime));
      assert.equal(module.bindings.filter((binding) => binding.shadows === alias.id).length, 2);
      const onlyType = module.bindings.find((binding) => binding.name === "onlyType");
      assert.ok(onlyType.references.length > 0);
      assert.ok(onlyType.references.every((reference) => reference.typeOnly && !reference.runtime));
      const source = readFileSync(resolve(root, "bindings.ts"));
      for (const binding of module.bindings) {
        assert.equal(
          source.subarray(binding.span.start, binding.span.end).toString(),
          binding.name,
        );
        assert.ok(module.scopes.some((scope) => scope.id === binding.scopeId));
      }
      for (const imported of module.imports.flatMap((entry) => entry.bindings)) {
        assert.ok(module.bindings.some((binding) => binding.id === imported.bindingId));
      }
      const literalLoads = await api.analyzeTypeScriptModules({
        root,
        files: ["literal-loads.ts"],
      });
      assert.equal(literalLoads.modules[0].complete, true);
      assert.deepEqual(
        literalLoads.modules[0].loads.map((load) => load.specifier),
        ["./template-import", "./template-require", "./wrapped-import", "./wrapped-require"],
      );
      const extra = await api.analyzeTypeScriptModules({
        root,
        files: ["all-type-imports.ts", "default-wrapped-as.ts"],
      });
      assert.equal(extra.modules[0].imports[0].typeOnly, true);
      assert.equal(extra.modules[0].imports[1].typeOnly, false);
      assert.equal(extra.modules[1].exports[0].local, "value");
      const loaders = await api.analyzeTypeScriptModules({
        root,
        files: [
          "wrapped-require.ts",
          "shadowed-eval.cjs",
          "commonjs-exports.cjs",
          "local-type-exports.ts",
        ],
      });
      assert.equal(
        loaders.modules.find((entry) => entry.fileName.endsWith("wrapped-require.ts")).loads.length,
        6,
      );
      assert.equal(
        loaders.modules.find((entry) => entry.fileName.endsWith("shadowed-eval.cjs")).complete,
        true,
      );
      assert.equal(
        loaders.modules.find((entry) => entry.fileName.endsWith("commonjs-exports.cjs")).complete,
        false,
      );
      assert.ok(
        loaders.modules
          .find((entry) => entry.fileName.endsWith("local-type-exports.ts"))
          .exports.slice(0, 3)
          .every((entry) => entry.typeOnly),
      );
      const ambient = await api.analyzeTypeScriptModules({
        root,
        files: [
          "empty-source-exports.ts",
          "optional-eval.cjs",
          "ambient-require.cts",
          "ambient-modules.d.ts",
        ],
      });
      assert.equal(
        ambient.modules.find((entry) => entry.fileName.endsWith("empty-source-exports.ts")).exports
          .length,
        2,
      );
      assert.equal(
        ambient.modules.find((entry) => entry.fileName.endsWith("optional-eval.cjs")).complete,
        true,
      );
      assert.equal(
        ambient.modules.find((entry) => entry.fileName.endsWith("ambient-require.cts")).loads
          .length,
        2,
      );
      assert.deepEqual(
        ambient.modules
          .find((entry) => entry.fileName.endsWith("ambient-modules.d.ts"))
          .exports.map((entry) => entry.exported),
        ["rootValue"],
      );
      const created = await api.analyzeTypeScriptModules({
        root,
        files: ["created-require.ts", "created-loader.ts"],
      });
      const shadowedCreated = created.modules.find((entry) =>
        entry.fileName.endsWith("created-require.ts"),
      );
      const renamedCreated = created.modules.find((entry) =>
        entry.fileName.endsWith("created-loader.ts"),
      );
      assert.equal(shadowedCreated.complete, false);
      assert.deepEqual(shadowedCreated.loads, []);
      assert.deepEqual(
        shadowedCreated.diagnostics.map((entry) => entry.message),
        ["Shadowed require is not a module loader"],
      );
      assert.equal(renamedCreated.complete, true);
      assert.deepEqual(renamedCreated.loads, []);
      assert.deepEqual(renamedCreated.diagnostics, []);
      const commonjs = await api.analyzeTypeScriptModules({
        root,
        files: [
          "commonjs-property-exports.cjs",
          "commonjs-update-exports.cjs",
          "ambient-commonjs-exports.cts",
          "default-global.ts",
          "default-wrapped-global.ts",
        ],
      });
      assert.ok(
        commonjs.modules
          .filter((entry) => entry.fileName.includes("commonjs-"))
          .every((entry) => !entry.complete),
      );
      assert.ok(
        commonjs.modules
          .filter((entry) => entry.fileName.includes("default-"))
          .every((entry) => entry.exports[0].local === ""),
      );
      assert.equal("ast" in module, false);
      assert.equal("source" in module, false);
    }
  },
);

test(
  "compiled module API fails closed on unsupported and invalid sources",
  { skip: !compiled },
  async () => {
    const cjs = require("../index.js");
    const esm = await import("../index.mjs");
    for (const api of [cjs, esm]) {
      const { modules } = await api.analyzeTypeScriptModules({
        root,
        files: [
          "dynamic.ts",
          "invalid.ts",
          "missing.ts",
          "unsupported.txt",
          "empty.ts",
          "wrapped-eval.ts",
        ],
      });
      for (const module of modules) {
        assert.equal(module.complete, module.fileName.endsWith("empty.ts"));
        if (!module.complete) {
          assert.ok(module.diagnostics.length > 0);
          for (const diagnostic of module.diagnostics) {
            assert.ok(
              ["sourceError", "parseError", "semanticError", "unsupported"].includes(
                diagnostic.kind,
              ),
            );
          }
        }
      }
      const dynamic = modules.find((module) => module.fileName.endsWith("dynamic.ts"));
      assert.equal(dynamic.loads.length, 0);
      assert.ok(
        dynamic.diagnostics.some((diagnostic) => diagnostic.message.includes("Shadowed require")),
      );
      assert.ok(
        dynamic.diagnostics.some((diagnostic) =>
          diagnostic.message.includes("Non-literal dynamic import"),
        ),
      );
      assert.deepEqual(await api.analyzeTypeScriptModules({ files: [] }), { modules: [] });
      await assert.rejects(api.analyzeTypeScriptModules({ root }), /files/);
      await assert.rejects(
        api.analyzeTypeScriptModules({ root: resolve(root, "bindings.ts"), files: [] }),
        /root is not a directory/,
      );
    }
  },
);

test(
  "opt-in source facts preserve module output and binding identity",
  { skip: !compiled },
  async () => {
    const { analyzeTypeScriptModules } = require("../index.js");
    const files = ["source-facts.ts", "source-object.js"];
    const sources = files.map((fileName) => ({
      fileName,
      text: readFileSync(resolve(root, fileName), "utf8"),
    }));
    const legacy = await analyzeTypeScriptModules({ root, files });
    const report = await analyzeTypeScriptModules({ root, files, sourceFacts: true });
    assert.deepEqual(
      await analyzeTypeScriptModules({ root, files: [], sources, sourceFacts: true }),
      report,
    );
    assert.deepEqual(
      report.modules.map(({ sourceFacts, ...rest }) => rest),
      legacy.modules,
    );
    const [module, js] = report.modules;
    assert.equal(module.complete, true, JSON.stringify(module.diagnostics));
    const { calls, objects, writes } = module.sourceFacts;
    const [run, idle] = module.imports[0].bindings;
    const [first, put, other, consume, nested, local] = calls;
    assert.equal(first.callee.bindingId, run.bindingId);
    assert.equal(
      calls.some((call) => call.callee.bindingId === idle.bindingId),
      false,
    );
    assert.equal(
      module.bindings.find((b) => b.id === nested.callee.bindingId).shadows,
      run.bindingId,
    );
    assert.deepEqual(
      first.arguments.map((a) => a.kind),
      ["member", "identifier", "dynamic"],
    );
    assert.equal(first.arguments[0].property, "field");
    assert.equal(put.callee.property, "put");
    assert.equal(first.initializerBindingId, module.bindings.find((b) => b.name === "value").id);
    assert.equal(put.arguments[0].bindingId, first.initializerBindingId);
    assert.notEqual(other.arguments[0].bindingId, first.initializerBindingId);
    assert.deepEqual(
      writes.map((w) => w.bindingId),
      [local.callee.bindingId],
    );
    assert.equal(local.arguments[0].kind, "spread");
    assert.deepEqual(
      calls.map((call) => call.mayBeSkipped),
      [false, false, false, false, false, false],
    );
    assert.equal(consume.arguments[2].kind, "object");
    assert.deepEqual(consume.arguments[2].span, objects[0].span);
    const [after, before, yes, string, missing, unknown, computed, repeated] = objects;
    const enabled = (obj) =>
      obj.properties.find((p) => p.key === "enabled" && p.effective)?.value ?? {
        kind: obj.unknownKeys ? "unknown" : "missing",
      };
    assert.deepEqual(
      after.properties.map((p) => p.value.kind),
      ["spread", "boolean"],
    );
    assert.deepEqual(enabled(after), { kind: "boolean", value: false });
    assert.deepEqual(enabled(js.sourceFacts.objects[0]), enabled(after));
    assert.deepEqual(enabled(before), { kind: "unknown" });
    assert.deepEqual(enabled(yes), { kind: "boolean", value: true });
    assert.deepEqual(enabled(string), { kind: "string", value: "false" });
    assert.deepEqual(enabled(missing), { kind: "missing" });
    assert.deepEqual(enabled(unknown), { kind: "unknown" });
    assert.deepEqual(enabled(computed), { kind: "unknown" });
    assert.deepEqual(enabled(repeated), enabled(after));

    const optionalReport = await analyzeTypeScriptModules({
      root,
      files: ["source-optional-calls.ts"],
      sourceFacts: true,
    });
    assert.equal(optionalReport.modules[0].complete, true);
    assert.deepEqual(
      optionalReport.modules[0].sourceFacts.calls.map((call) => [call.optional, call.mayBeSkipped]),
      [
        [true, true],
        [false, true],
        [false, true],
        [true, true],
        [false, true],
        [false, false],
        [false, false],
        [false, true],
        [false, true],
      ],
    );

    const unsaved = { fileName: "unsaved.ts", text: sources[0].text };
    const invalid = {
      fileName: "invalid.ts",
      text: readFileSync(resolve(root, "invalid.ts"), "utf8"),
    };
    const { modules } = await analyzeTypeScriptModules({
      root,
      files: ["source-object.js"],
      sources: [
        unsaved,
        invalid,
        {
          fileName: "source-object.js",
          text: readFileSync(resolve(root, "source-override.js"), "utf8"),
        },
      ],
      sourceFacts: true,
    });
    assert.equal(modules[0].diagnostics[0].kind, "parseError");
    assert.deepEqual(enabled(modules[1].sourceFacts.objects[0]), { kind: "boolean", value: true });
    assert.deepEqual(modules[2].sourceFacts, module.sourceFacts);
    await assert.rejects(
      analyzeTypeScriptModules({ root, files: [], sources: [unsaved, unsaved] }),
      /Duplicate module source/,
    );
  },
);
