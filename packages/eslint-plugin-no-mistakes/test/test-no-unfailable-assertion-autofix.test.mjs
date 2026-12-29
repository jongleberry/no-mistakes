import { expect, it } from "vitest";
import { fixture, getLinter, plugin } from "./helpers.mjs";

const name = "test-no-unfailable-assertion";
const input = fixture(`${name}/commented-query.test.js`);

it.each([false, true])("keeps matcher comments with jestDomSetup=%s", (jestDomSetup) => {
  const result = getLinter().verifyAndFix(input, {
    plugins: { "no-mistakes": plugin },
    rules: { [`no-mistakes/${name}`]: ["error", { jestDomSetup }] },
  });
  expect(result.output).toBe(input);
  expect(result.messages[0].suggestions).toBeUndefined();
  expect(result.messages.map((message) => message.messageId)).toEqual(["throwing-query"]);
});

it("keeps comments inside the query when removing the wrapper", () => {
  const text = fixture(`${name}/query-argument.test.js`);
  const result = getLinter().verifyAndFix(text, {
    plugins: { "no-mistakes": plugin },
    rules: { [`no-mistakes/${name}`]: "error" },
  });
  expect(result.output).toBe(text);
  expect(result.messages[0].suggestions[0].fix.text).toBe(
    'screen.getByText(/* button label */ "Save")',
  );
});

it("keeps a comment between expect and the query it would retain", async () => {
  const text = fixture(`${name}/leading-comment.test.js`);
  const result = getLinter().verifyAndFix(text, {
    plugins: { "no-mistakes": plugin },
    rules: { [`no-mistakes/${name}`]: "error" },
  });
  expect(result.messages[0].suggestions).toBeUndefined();
  expect(result.messages.map((message) => message.messageId)).toEqual(["throwing-query"]);
  await expect(result.output).toMatchFileSnapshot("snapshots/leading-comment.snap");
});

it.each([
  ["probe-count", "removeAssertion"],
  ["probe-double", "removeAssertion"],
  ["probe-root", "assertInDocument"],
])("leaves %s unchanged under --fix", (file, messageId) => {
  const text = fixture(`${name}/${file}.test.ts`);
  const result = getLinter().verifyAndFix(text, {
    plugins: { "no-mistakes": plugin },
    rules: { [`no-mistakes/${name}`]: "error" },
  });
  expect(result.output).toBe(text);
  expect(result.messages).toMatchObject([
    { messageId: "throwing-query", suggestions: [{ messageId }] },
  ]);
});
