import assert from "node:assert/strict";
import { readdirSync, readFileSync } from "node:fs";
import { readFile } from "node:fs/promises";
import { glob } from "tinyglobby";
import { beforeAll, describe, expect, it, test } from "vitest";
import { register, registerAll } from "./registry";

const loadOrder = () => readFileSync("data/local-helper.json", "utf8");

test("arrow", () => {
  assert.ok(readFileSync("data/arrow.json", "utf8"));
});

it("function", function () {
  assert.ok(readFileSync("data/function.json", "utf8"));
});

function readsByReference() {
  assert.ok(readFileSync("data/reference.json", "utf8"));
}
test("reference", readsByReference);

test("async", async () => {
  assert.ok(await readFile("data/async.json", "utf8"));
});

test("options", { timeout: 1000 }, () => {
  assert.ok(readFileSync("data/options.json", "utf8"));
});

test("wrapped", (() => {
  assert.ok(readFileSync("data/wrapped.json", "utf8"));
}) as () => void);

test("helper", () => {
  assert.ok(loadOrder());
});

const loader = {
  load() {
    return readFileSync("data/object-loader.json", "utf8");
  },
};
test("object loader", () => {
  expect(loader.load()).toBeTruthy();
});

test("early return", () => {
  if (process.platform === "win32") {
    return;
  }
  assert.ok(readFileSync("data/early-return.json", "utf8"));
});

test("directory", () => {
  assert.equal(readdirSync("data/directory").length, 1);
});

test("glob", async () => {
  assert.equal((await glob("data/globbed/*.json")).length, 1);
});

test("url", () => {
  assert.ok(readFileSync(new URL("../data/url.json", import.meta.url), "utf8"));
});

beforeAll(() => {
  assert.ok(readFileSync("data/hook.json", "utf8"));
});

describe("suite", () => {
  const order = readFileSync("data/describe.json", "utf8");

  it("nested", () => {
    assert.ok(order);
    assert.ok(readFileSync("data/nested.json", "utf8"));
  });
});

registerAll([() => readFileSync("data/array-argument.json", "utf8")]);

register(process.env.CI ? () => readFileSync("data/conditional-argument.json", "utf8") : undefined);
