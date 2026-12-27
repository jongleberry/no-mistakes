import { expect, test } from "vitest";
import { stale } from "@thistle/sprig";
function safe() { return []; }
test("callback", () => expect(stale(safe)).toBeDefined());
