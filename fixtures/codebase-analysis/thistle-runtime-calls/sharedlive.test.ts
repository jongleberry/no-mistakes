import { expect, test } from "vitest";
import { share } from "@thistle/sprig";
import { sweep } from "./sweep";
function safe() { return []; }
share(safe);
test("callback", () => expect(share(sweep)).toBeDefined());
