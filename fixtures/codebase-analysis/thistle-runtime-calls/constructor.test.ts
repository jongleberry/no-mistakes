import { expect, test } from "vitest";
import { Runner } from "@thistle/sprig";
import { sweep } from "./sweep";
test("callback", () => expect(new Runner(sweep)).toBeDefined());
