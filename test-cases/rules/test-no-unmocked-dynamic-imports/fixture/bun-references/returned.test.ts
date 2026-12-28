import { expect, test } from "bun:test";
import { pick } from "./returned";
test("returned loader", async () => {
  const load = pick();
  expect((await load!()).value).toBe("real");
});
