import { expect, test } from "vitest";
import { across, launch } from "@thistle/sprig";
function safe() { return []; }
launch();
test("callback", () => expect(across(safe)).toBeDefined());
