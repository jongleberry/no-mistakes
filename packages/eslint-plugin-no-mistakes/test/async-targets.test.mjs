import { readFileSync } from "node:fs";
import { expect, it } from "vitest";
import { lint } from "./helpers.mjs";

it("resolves destructured targets before the namespace import is visited", () => {
  const text = readFileSync(new URL("fixtures/later-import.mjs.txt", import.meta.url), "utf8");
  const messages = lint(text, { "no-mistakes/no-argv-main-guard": "error" }, "src/main.mjs");
  expect(messages.map((message) => message.messageId)).toEqual(["argvMain"]);
});
