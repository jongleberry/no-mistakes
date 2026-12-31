import { expect, it } from "vitest";
import { require } from "./helpers.mjs";

const { pathAllowed } = require("../src/rules/module-mock-helpers");

it("reuses patterns without retaining file decisions or mixing options", () => {
  const options = {
    includePathPatterns: ["src/**/*.js"],
    excludePathPatterns: ["/[/", "/test[.]js$/"],
  };
  expect(pathAllowed("src/a.js", options)).toBe(true);
  expect(pathAllowed("src/a.test.js", options)).toBe(false);
  expect(pathAllowed("src/a.test.js", { includePathPatterns: ["src/**"] })).toBe(true);
  expect(pathAllowed("lib/a.js", options)).toBe(false);
});
