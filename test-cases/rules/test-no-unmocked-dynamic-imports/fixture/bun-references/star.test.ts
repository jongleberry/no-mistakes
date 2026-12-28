import { expect, test } from "bun:test";
import * as barrel from "./star-barrel";
test("star", async () => {
  expect((await barrel.load()).value).toBe("real");
});
