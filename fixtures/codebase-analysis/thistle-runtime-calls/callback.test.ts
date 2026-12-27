import { expect, test } from "vitest";
import { run } from "@thistle/sprig";
import { sweep } from "./sweep";
test("callback", () => expect(run(sweep)).toBeDefined());
