import { expect, test } from "vitest";
import { live, start } from "@thistle/sprig";
function safe() { return []; }
start();
test("callback", () => expect(live(safe)).toBeDefined());
