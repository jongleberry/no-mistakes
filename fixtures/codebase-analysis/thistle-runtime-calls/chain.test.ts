import { expect, test } from "vitest";
import { chain } from "@thistle/sprig";
function invoke(fn) { fn(); }
test("callback", () => expect(chain(invoke)).toBeDefined());
