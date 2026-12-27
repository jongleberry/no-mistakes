import { expect, test } from "vitest";
import { quiet } from "@thistle/sprig";
test("quiet", () => expect(quiet()).toEqual([]));
