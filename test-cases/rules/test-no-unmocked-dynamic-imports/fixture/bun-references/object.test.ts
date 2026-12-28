import { expect, test } from "bun:test";
import { loaders } from "./object-barrel";
test("object", async () => {
  expect((await loaders.load()).value).toBe("real");
});
