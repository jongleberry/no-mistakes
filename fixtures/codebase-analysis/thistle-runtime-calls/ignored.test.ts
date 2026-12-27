import { expect, test } from "vitest";
import { ignore } from "@thistle/sprig";
import { sweep } from "./sweep";
test("callback", () => expect(ignore(sweep)).toBeDefined());
