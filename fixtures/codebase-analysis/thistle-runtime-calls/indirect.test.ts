import { expect, test } from "vitest";
import { chain } from "@thistle/sprig";
function helper(fn) { fn(); }
function invoke(fn) { helper(fn); }
test("callback", () => expect(chain(invoke)).toBeDefined());
