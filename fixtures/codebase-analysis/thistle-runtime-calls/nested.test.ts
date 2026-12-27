import { expect, test } from "vitest";
import { nested } from "@thistle/sprig";
import { sweep } from "./sweep";
test("callback", () => expect(nested(sweep)).toBeDefined());
