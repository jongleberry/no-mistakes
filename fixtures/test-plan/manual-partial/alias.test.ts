import { expect, test } from "vitest";
import { alias } from "./bridge";
alias.doMock("./clock");
test("alias", async () => expect((await import("./clock")).value).toBe("manual"));
