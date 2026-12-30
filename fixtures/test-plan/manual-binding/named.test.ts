import { expect, test } from "vitest";
import { tools } from "./bridge";
const path = `./clock`;
tools.doMock(path);
test("loads the manual clock", async () => {
  expect((await import("./clock")).value).toBe("manual");
});
