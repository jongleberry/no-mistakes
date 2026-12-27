import { expect, test } from "vitest";
import { begin } from "./packages/sprig/index.js";
import { pipe } from "@thistle/sprig";
function safe() { return []; }
begin();
test("callback", () => expect(pipe(safe)).toBeDefined());
