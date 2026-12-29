// no-mistakes-disable-file test-correspondence -- exercises pairs of plugin rules on saved documentation examples
import { expect, it } from "vitest";
import { headingSection, rulePages, snippetFilename, sourceFences } from "./docs-snippets.mjs";
import { lint } from "./helpers.mjs";

const pages = rulePages();
it.each([
  ["ts-no-const-aliases", "ts-no-function-aliases"],
  ["async-call-disposition", "no-inline-noop-promise-catch"],
  ["playwright-defaults", "playwright-literals"],
  ["react-no-use-promise-resolve", "ts-no-const-aliases"],
  ["react-no-nullish-react-node", "ts-no-const-aliases"],
  ["nextjs-metadata-exports-location", "ts-no-export-renaming"],
  ["playwright-consistent-attribute", "playwright-unique"],
  ["playwright-consistent-attribute", "playwright-require-interactive-test-id"],
])("%s allowed examples also satisfy %s", (owner, other) => {
  const page = pages.find(({ ruleId }) => ruleId === owner);
  const examples = sourceFences(headingSection(page.body, "Allowed"));
  expect(examples.length).toBeGreaterThan(0);
  for (const { code, lang } of examples) {
    const messages = lint(code, { [`no-mistakes/${other}`]: "error" }, snippetFilename(code, lang));
    expect(messages).toEqual([]);
  }
});
