import { readFile, readFileSync } from "node:fs";
import { promisify } from "node:util";
import { expect, it } from "vitest";

let read = promisify(readFile);
read = async () => "stub";

it("uses a replacement reader", async () => {
  expect(await read("config.json")).toBe("stub");
});

it("overwrites a config value through a destructuring assignment", () => {
  let value = readFileSync("config.json", "utf8");
  ({ value } = { value: "stub" });
  expect(value).toBe("stub");
});

it("still follows a config read assigned through a destructuring pattern", () => {
  let value: string;
  ({ value } = JSON.parse(readFileSync("config.json", "utf8")));
  expect(value).toBe("pinned");
});

it("preserves the read value when a missing property defaults to itself", () => {
  let value = readFileSync("config.json", "utf8");
  ({ value = value } = { __proto__: null, other: "stub" });
  expect(value).toBe("pinned");
});

it("uses a supplied destructured property before its default", () => {
  let value = readFileSync("config.json", "utf8");
  ({ value = value } = { value: "stub" });
  expect(value).toBe("stub");
});

it("does not prove that a getter preserves the defaulted read value", () => {
  let value = readFileSync("config.json", "utf8");
  let ignored: number;
  ({ other: ignored, value = value } = {
    get other() {
      this.value = "stub";
      return 0;
    },
  });
  expect(value).toBe("stub");
});

it("does not prove self-default preservation when an initializer has effects", () => {
  let value = readFileSync("config.json", "utf8");
  ({ value = value } = { other: (Object.prototype.value = "stub") });
  expect(value).toBe("stub");
});

it("does not prove a self-default when an earlier pattern default can change the source", () => {
  let value = readFileSync("config.json", "utf8");
  let ignored: string;
  ({ other: ignored = (Object.prototype.value = "stub"), value = value } = {});
  delete Object.prototype.value;
  expect(value).toBe("stub");
});

it("does not prove a self-default after a write to the source prototype", () => {
  let priorValue = readFileSync("config.json", "utf8");
  Object.prototype.priorValue = "stub";
  ({ priorValue = priorValue } = {});
  delete Object.prototype.priorValue;
  expect(priorValue).toBe("stub");
});

it("does not prove a self-default after updating the source prototype", () => {
  let priorCount = readFileSync("config.json", "utf8");
  Object.prototype.priorCount++;
  ({ priorCount = priorCount } = {});
  delete Object.prototype.priorCount;
  expect(priorCount).toBeNaN();
});

it("does not prove a default when a destructuring assignment can set the inherited key", () => {
  let text = readFileSync("config.json", "utf8");
  [Object.prototype.text] = ["stub"];
  ({ text = text } = {});
  delete Object.prototype.text;
  expect(text).toBe("stub");
});

it("does not assume the source order of a called function is its execution order", () => {
  let text = readFileSync("config.json", "utf8");
  install();
  ({ text = text } = {});
  delete Object.prototype.text;
  expect(text).toBe("stub");
  function install() {
    Object.prototype.text = "stub";
  }
});
