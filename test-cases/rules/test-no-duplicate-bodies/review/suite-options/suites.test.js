import { describe, test } from "node:test";
import { test as browser } from "@playwright/test";
import { options } from "./options.js";

describe("node", options, () => {
  test("one", () => count());
  test("two", () => count());
});
browser.describe("browser", options, () => {
  browser("open", () => visit());
  browser("close", () => visit());
});
describe("factory", makeOptions(), () => {
  test("three", () => count());
});

function register() {}
const setup = () => {};
describe("ignored", register, () => {
  test("four", () => count());
});
browser.describe("ignored", setup, () => {
  browser("reload", () => visit());
});
test("unknown", externalOptions, () => count());

const registrars = { register() {}, setup: () => {}, options: {} };
describe("method", registrars.register, () => {
  test("ignored one", () => missed());
  test("ignored two", () => missed());
});
browser.describe("property", registrars["setup"], () => {
  browser("ignored open", () => visit());
});
describe("member options", registrars.options, () => {
  test("five", () => count());
});
const details = { get options() { return {}; } };
describe("getter", details.options, () => {
  test("six", () => count());
});
const fromFactory = makeRegistrar();
describe("unknown member", fromFactory.options, () => {
  test("seven", () => count());
});

for (const variant of [{}, {}]) {
  describe("node variant", variant, () => {
    test("north", () => navigate());
    test("south", () => navigate());
  });
  browser.describe("browser variant", variant, () => {
    browser("first page", () => render());
    browser("second page", () => render());
  });
}

for (const callback of [() => {}, function () {}]) {
  describe("callback variant", callback, () => {
    test("ignored north", () => navigate());
    test("ignored south", () => navigate());
  });
}
