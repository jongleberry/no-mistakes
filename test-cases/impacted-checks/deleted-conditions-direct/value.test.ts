import { expect, test } from "bun:test";
import { value } from "@fixture/kit/value";
test("loads the runtime export", () => expect(value).toBeTruthy());
