import { expect, test } from "bun:test";
import { Loader } from "./method";
test("method", async () => {
  expect((await new Loader().load()).value).toBe("real");
});
