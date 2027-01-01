import assert from "node:assert/strict";
import { existsSync, readFileSync } from "node:fs";
import { resolve } from "node:path";
import { describe, it } from "vitest";
import { headingSection, sourceFences } from "./docs-snippets.mjs";
import { __dirname, plugin } from "./helpers.mjs";

describe("docs coverage", () => {
  it("documents every exported ESLint rule", () => {
    const repo = resolve(__dirname, "../../..");
    const index = readFileSync(resolve(repo, "docs/eslint-rules/README.md"), "utf8");
    for (const ruleId of Object.keys(plugin.rules).sort()) {
      const file = `${ruleId}.md`;
      const path = resolve(repo, "docs/eslint-rules", file);
      assert.ok(existsSync(path), `missing docs for ${ruleId}`);
      assert.ok(index.includes(file), `docs/eslint-rules/README.md must link ${file}`);
      const overview = readFileSync(path, "utf8");
      const reference = resolve(
        repo,
        "plugins/no-mistakes/skills/no-mistakes/references/docs/eslint-rules",
        file,
      );
      const body = readFileSync(reference, "utf8");
      for (const section of ["Why", "Disallowed", "Allowed", "Related rules"]) {
        assert.match(overview, new RegExp(`^## ${section}$`, "m"), `${file} needs ${section}`);
      }
      for (const section of ["Options", "Fix", "Suppression"]) {
        const heading = new RegExp(`^## ${section}$`, "m");
        assert.match(body, heading, `${file} reference needs ${section}`);
        assert.doesNotMatch(overview, heading, `${file} keeps ${section} guidance`);
      }
      checkExamples(file, overview, body);

      const optionNames = schemaPropertyNames(plugin.rules[ruleId].meta.schema);
      for (const optionName of optionNames) {
        assert.ok(body.includes(`\`${optionName}\``), `${file} must document ${optionName}`);
      }
      if (optionNames.length === 0) {
        assert.match(
          body,
          /This rule has no options\.|The schema accepts an options object\./,
          `${file} must state whether it has options`,
        );
      }
    }
  });

  for (const [fixture, section] of [
    ["allowed-drift", "Allowed"],
    ["disallowed-drift", "Disallowed"],
    ["wrong-section", "Suppression"],
    ["not-source", "Suppression"],
  ]) {
    it(`rejects bundled example drift in ${fixture}`, () => {
      const read = (name) =>
        readFileSync(resolve(__dirname, "fixtures/docs-examples", `${name}.md`), "utf8");
      const overview = read("public");
      const reference = read(fixture);
      assert.throws(() => checkExamples(fixture, overview, reference), new RegExp(section));
    });
  }

  it("documents presets and public rule options", () => {
    const repo = resolve(__dirname, "../../..");
    const index = readFileSync(resolve(repo, "docs/eslint-rules/README.md"), "utf8");
    const pluginDoc = readFileSync(resolve(repo, "docs/eslint-plugin.md"), "utf8");

    for (const preset of Object.keys(plugin.configs).sort()) {
      assert.ok(index.includes(`configs.${preset}`), `missing configs.${preset} in rule index`);
      assert.ok(pluginDoc.includes(`configs.${preset}`), `missing configs.${preset} in plugin doc`);
    }

    for (const [ruleId, rule] of Object.entries(plugin.rules)) {
      const optionNames = schemaPropertyNames(rule.meta.schema);
      if (optionNames.length === 0) continue;
      assert.ok(pluginDoc.includes(`\`${ruleId}\``), `missing ${ruleId} option entry`);
      for (const optionName of optionNames) {
        assert.ok(
          pluginDoc.includes(`\`${optionName}`),
          `missing ${optionName} in central option reference`,
        );
      }
    }

    assert.match(pluginDoc, /`no-localhost-env-fallback` offers to remove the loopback default\./);
    assert.match(pluginDoc, /`async-call-disposition` offers a\n`void` prefix/);
    assert.match(pluginDoc, /`async-try-catch-return-await`\noffers `await`/);
  });
});

function schemaPropertyNames(schema) {
  const names = new Set();
  const visit = (value) => {
    if (!value || typeof value !== "object") return;
    for (const [name, child] of Object.entries(value.properties ?? {})) {
      names.add(name);
      visit(child);
    }
    if (Array.isArray(value.items)) value.items.forEach(visit);
    else visit(value.items);
  };
  schema.forEach(visit);
  return [...names].sort();
}

function checkExamples(file, overview, body) {
  // The snippet suite executes the public examples with the bundled options.
  for (const section of ["Disallowed", "Allowed"]) {
    const examples = sourceFences(headingSection(overview, section));
    assert.ok(examples.length, `${file} needs a ${section} source example`);
    assert.deepEqual(
      sourceFences(headingSection(body, section)),
      examples,
      `${file} bundled ${section} examples differ from the public examples`,
    );
  }
  assert.ok(
    sourceFences(headingSection(body, "Suppression")).some(({ code }) => code.trim()),
    `${file} needs a source example in Suppression`,
  );
}
