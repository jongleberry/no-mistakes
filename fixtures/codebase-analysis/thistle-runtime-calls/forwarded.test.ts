import { expect, test } from "vitest";
import { forward } from "@thistle/sprig";
import { sweep } from "./sweep";
test("callback", () => expect(forward(sweep)).toBeDefined());
