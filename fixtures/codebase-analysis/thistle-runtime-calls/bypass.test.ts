import { expect, test } from "vitest";
import { pipe, begin } from "@thistle/sprig";
function safe() { return []; }
begin();
test("callback", () => expect(pipe(safe)).toBeDefined());
