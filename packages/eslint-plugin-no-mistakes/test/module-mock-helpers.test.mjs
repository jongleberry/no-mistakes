import { expect, it } from "vitest";
import { require } from "./helpers.mjs";

const { pathAllowed } = require("../src/rules/module-mock-helpers");

it("applies include and exclude path patterns independently per options object and ignores invalid regexes", () => {
  const options = {
    includePathPatterns: ["src/**/*.js"],
    excludePathPatterns: ["/[/", "/test[.]js$/"],
  };
  expect(pathAllowed("src/a.js", options)).toBe(true);
  expect(pathAllowed("src/a.test.js", options)).toBe(false);
  expect(pathAllowed("src/a.test.js", { includePathPatterns: ["src/**"] })).toBe(true);
  expect(pathAllowed("lib/a.js", options)).toBe(false);
});
