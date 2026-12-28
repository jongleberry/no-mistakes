import { expect, test } from "bun:test";
import * as barrel from "./forward-barrel";
test("forward", async () => {
  expect((await barrel.load()).value).toBe("real");
});
