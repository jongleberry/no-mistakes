import { expect, test } from "vitest";
import { share } from "@thistle/sprig";
function safe() { return []; }
test("callback", () => expect(share(safe)).toBeDefined());
