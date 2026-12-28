import { expect, test } from "bun:test";
import * as barrel from "./destructure-barrel";
test("destructure", async () => {
  const { load } = barrel;
  expect((await load()).value).toBe("real");
});
