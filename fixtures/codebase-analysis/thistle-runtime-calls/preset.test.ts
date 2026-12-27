import { expect, test } from "vitest";
import { preset } from "@thistle/sprig";
test("callback", () => expect(preset()).toBeDefined());
