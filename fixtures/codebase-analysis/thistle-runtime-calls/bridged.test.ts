import { relay } from "@thistle/relay";
import { expect, test } from "vitest";
import { chain } from "@thistle/sprig";
function invoke(fn) { relay(fn); }
test("callback", () => expect(chain(invoke)).toBeDefined());
