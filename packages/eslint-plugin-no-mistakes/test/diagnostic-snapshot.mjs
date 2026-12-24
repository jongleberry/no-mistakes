import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { __dirname, getLinter, lint, linterCwd, plugin, runOxlint } from "./helpers.mjs";
import {
  eslintFindings,
  oxlintFindings,
  relativeDiagnosticFile,
  snapshotOptions,
} from "./diagnostic-snapshot-format.mjs";
export {
  normalizeDiagnosticText,
  relativeDiagnosticFile,
  snapshotDocument,
  eslintFindings,
  oxlintFindings,
} from "./diagnostic-snapshot-format.mjs";

// messages() stores one option value, even when that value is an array.
function messageSetting(option) {
  if (option === undefined) return "error";
  return ["error", option];
}

// RuleTester `options` is the array spread after the severity.
function testerSetting(options) {
  if (options === undefined) return "error";
  return ["error", ...options];
}

export function pluginFindings(
  code,
  rule,
  option,
  filename = "fixture.jsx",
  globals = {},
  sourceType = "module",
) {
  return eslintFindings(
    lint(code, { [`no-mistakes/${rule}`]: messageSetting(option) }, filename, globals, sourceType),
    filename,
  );
}

export function configuredFindings(
  code,
  rules,
  filename = "fixture.jsx",
  globals = {},
  sourceType = "module",
) {
  return eslintFindings(lint(code, rules, filename, globals, sourceType), filename);
}

// RuleTester cases carry their own languageOptions. helpers.lint would switch
// TypeScript files onto the TS parser and change which branches run.
export function languageOptionsFindings({ code, rule, options, filename, languageOptions }) {
  const linter = getLinter(filename ? linterCwd(filename) : process.cwd());
  return eslintFindings(
    linter.verify(
      code,
      {
        // `**/*` does not match RuleTester filenames. `**` is the pattern
        // RuleTester's default config uses so every filename is linted.
        files: ["**"],
        languageOptions,
        plugins: { "no-mistakes": plugin },
        rules: { [`no-mistakes/${rule}`]: testerSetting(options) },
      },
      filename,
    ),
    filename || "",
  );
}

export function snapshotCases(cases) {
  return [...cases]
    .map((item) => ({
      file: item.file ?? "fixture.jsx",
      findings: item.findings,
      name: item.name,
      options: item.options === undefined ? null : item.options,
      ...(item.rule ? { rule: item.rule } : {}),
      ...(item.sourceType ? { sourceType: item.sourceType } : {}),
    }))
    .sort(
      (left, right) =>
        String(left.rule ?? "").localeCompare(String(right.rule ?? "")) ||
        String(left.name).localeCompare(String(right.name)),
    );
}

// Source order, not alphabetical. Findings inside each row are already sorted.
export function snapshotSuite(rule, languageOptions, suite) {
  const rows = [];
  for (const kind of ["valid", "invalid"]) {
    for (const item of suite[kind] ?? []) {
      const code = typeof item === "string" ? item : item.code;
      const filename = typeof item === "object" && item.filename ? item.filename : undefined;
      const options = typeof item === "object" && item.options !== undefined ? item.options : null;
      const caseLanguage = {
        ...languageOptions,
        ...(typeof item === "object" ? item.languageOptions : undefined),
      };
      const findings = languageOptionsFindings({
        code,
        filename,
        languageOptions: caseLanguage,
        options: options ?? undefined,
        rule,
      });
      // RuleTester rejects parsing failures before checking rule diagnostics.
      if (findings.some((finding) => finding.fatal)) {
        throw new Error(`${kind} ${rule} case ${filename ?? "<input>"} failed to parse`);
      }
      // Nonfatal diagnostics from other rules do not satisfy this rule's guard.
      const reported = findings.filter((item) => item.ruleId === `no-mistakes/${rule}`);
      if (
        (kind === "invalid" && reported.length === 0) ||
        (kind === "valid" && reported.length > 0)
      ) {
        throw new Error(
          `${kind} ${rule} case ${filename ?? "<input>"} produced ${reported.length} diagnostics`,
        );
      }
      rows.push({
        file: filename ? relativeDiagnosticFile(filename, filename) : "<input>",
        findings,
        kind,
        options: snapshotOptions(options),
      });
    }
  }
  return rows;
}

const snippetRoot = resolve(__dirname, "../../../test-cases/eslint-snippets/fixture");

export function compareSnippetWithOxlint({ rule, dir, file, config, options }) {
  const fullDir = resolve(snippetRoot, dir);
  const fullPath = resolve(fullDir, file);
  const source = readFileSync(fullPath, "utf8");
  const eslint = pluginFindings(source, rule, options, `${dir}/${file}`);
  const oxResult = runOxlint({ config: resolve(fullDir, config), files: [fullPath] });
  if (oxResult.error) throw oxResult.error;
  const oxlint = oxResult
    .forFile(fullPath)
    .map((diagnostic) => ({
      code: diagnostic.code,
      line: diagnostic.labels[0].span.line,
      message: diagnostic.message,
    }))
    .sort((left, right) => left.line - right.line || left.message.localeCompare(right.message));
  return { eslint, oxlint };
}

// `// report` and `// unanalyzable` mark the expected lines of a fixture. ESLint
// and Oxlint must both report exactly those lines.
export function compareMarkedSnippets({ rule, dir, files }) {
  const fullDir = resolve(snippetRoot, dir);
  const paths = files.map((file) => resolve(fullDir, file));
  const config = resolve(fullDir, ".oxlintrc.json");
  const setting = JSON.parse(readFileSync(config, "utf8")).rules[`no-mistakes/${rule}`];
  const oxResult = runOxlint({ config, files: paths });
  if (oxResult.error) throw oxResult.error;
  return files.map((file, index) => {
    const source = readFileSync(paths[index], "utf8");
    const eslint = pluginFindings(source, rule, [].concat(setting)[1], file);
    const oxlint = oxlintFindings(oxResult.forFile(paths[index], rule), file);
    const expected = source.split("\n").flatMap((line, at) => {
      const mark = /(?:\/\/|\{\/\*) (report|unanalyzable)(?: \*\/\})?$/.exec(line)?.[1];
      return mark ? [`${at + 1} ${mark}`] : [];
    });
    const mark = (item) =>
      `${item.line} ${item.message.startsWith("Could not resolve") ? "unanalyzable" : "report"}`;
    return {
      eslint,
      expected: { eslint: expected, oxlint: expected },
      file,
      reported: { eslint: eslint.map(mark), oxlint: oxlint.map(mark) },
    };
  });
}
