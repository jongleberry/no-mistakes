import { expect, test } from "vitest";
import { local } from "./bridge";
local.doMock("./clock");
test("a local method leaves the clock alone", async () => {
  expect((await import("./clock")).value).toBe("real");
});
