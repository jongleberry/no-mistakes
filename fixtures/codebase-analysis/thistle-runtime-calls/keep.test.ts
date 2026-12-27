import { expect, test } from "vitest";
import { keep, enter } from "@thistle/sprig";
function safe() { return []; }
enter();
test("callback", () => expect(keep(safe)).toBeDefined());
