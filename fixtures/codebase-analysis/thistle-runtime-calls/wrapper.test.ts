import { expect, test } from "vitest";
import { run } from "@thistle/sprig";
import { sweep } from "./sweep";
function wrap(cb: () => unknown) { return run(cb); }
test("callback", () => expect(wrap(sweep)).toBeDefined());
