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
