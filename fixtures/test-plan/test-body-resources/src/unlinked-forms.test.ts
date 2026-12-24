import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { it } from "vitest";
import { register } from "./registry";

it("named function", function readsFixture() {
  assert.ok(readFileSync("data/named-function.json", "utf8"));
});

class OrderLoader {
  load() {
    return readFileSync("data/class-instance.json", "utf8");
  }
}
it("class instance", () => {
  const loader = new OrderLoader();
  assert.ok(loader.load());
});

register({
  load: () => readFileSync("data/object-argument.json", "utf8"),
});
