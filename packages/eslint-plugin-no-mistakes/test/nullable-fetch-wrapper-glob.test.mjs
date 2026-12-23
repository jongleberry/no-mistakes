import { expect, it } from "vitest";
import { require } from "./helpers.mjs";

const { canMatchPath } = require("../src/rules/nullable-fetch-wrapper-glob");
const { getterPath } = require("../src/rules/nullable-fetch-wrapper-path");
const { patternToRegExp } = require("../src/rules/async-patterns");

function words(alphabet, length) {
  let last = [[]];
  const all = [[]];
  for (let size = 1; size <= length; size += 1) {
    last = last.flatMap((word) => alphabet.map((part) => [...word, part]));
    all.push(...last);
  }
  return all;
}

// A template literal with one expression for each `{}`.
function template(parts) {
  const texts = parts
    .join("")
    .split("{}")
    .map((text) => ({ value: { cooked: text, raw: text } }));
  const expressions = texts.slice(1).map(() => ({ type: "CallExpression" }));
  return { type: "TemplateLiteral", quasis: texts, expressions };
}

it("rejects exactly the short globs that no fetched path matches", { timeout: 60_000 }, () => {
  const paths = words(["a", "/", "{}", "?", "#"], 6)
    .map((parts) => getterPath(template(parts), null))
    .filter((path) => path !== null);
  const unique = [...new Set(paths)];
  // `/.../` is a regex, which the rule does not judge.
  const globs = words(["a", "/", "{", "}", "*", "?", "#"], 4)
    .map((parts) => parts.join(""))
    .filter((glob) => !(glob.length > 2 && glob.startsWith("/") && glob.endsWith("/")));
  const wrong = globs.filter((glob) => {
    const regex = patternToRegExp(glob);
    return canMatchPath(glob) !== unique.some((path) => regex.test(path));
  });
  expect(wrong).toEqual([]);
});
