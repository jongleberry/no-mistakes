import { expect, test } from "vitest";
import { tools } from "@thistle/sprig";
import { sweep } from "./sweep";
test("callback", () => expect(tools.run(sweep)).toBeDefined());
