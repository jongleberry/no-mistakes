import { expect, test } from "vitest";
import { local, unrelated } from "./bridge";
local.doMock("./clock");
unrelated.doMock(process.env.MOCK_PATH ?? "./clock");
test("ordinary", async () => expect((await import("./clock")).value).toBe("real"));
