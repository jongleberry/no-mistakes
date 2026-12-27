import { expect, test } from "vitest";
import { read } from "@thistle/sprig";
test("meadow", () => expect(read()).toBeDefined());
