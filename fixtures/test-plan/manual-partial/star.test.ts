import { expect, test } from "vitest";
import { vi } from "./star";
vi.doMock("./clock");
test("star", async () => expect((await import("./clock")).value).toBe("manual"));
