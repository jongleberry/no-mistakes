import { expect, test } from "vitest";
import "./helper";
test("wrapped", async () => expect((await import("./clock")).value).toBe("manual"));
