import { expect, test } from "bun:test";
import load from "./default";
test("default", async () => {
  expect((await load()).value).toBe("real");
});
