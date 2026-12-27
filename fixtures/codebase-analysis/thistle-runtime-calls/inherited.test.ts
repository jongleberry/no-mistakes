import { expect, test } from "vitest";
import { Child } from "@thistle/sprig";
test("inherited", () => expect(Child.list()).toBeDefined());
