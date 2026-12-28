import { expect, test } from "bun:test";
import { locale } from "./computed";
test("computed", async () => {
  expect((await locale("./dep")).value).toBe("real");
});
