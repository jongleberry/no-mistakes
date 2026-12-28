import { expect, test } from "bun:test";
import * as barrel from "./named-barrel";
test("named", async () => {
  expect((await barrel.load()).value).toBe("real");
});
