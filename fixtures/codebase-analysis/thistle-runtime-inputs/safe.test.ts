import { expect, test } from "vitest";
import { other } from "./packages/sprig/index.js";
import { pipe } from "@thistle/sprig";
function safe() { return []; }
other();
test("callback", () => expect(pipe(safe)).toBeDefined());
