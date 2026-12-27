import { expect, test } from "vitest";
import { read } from "@thistle/sprig";
test("uncalled", () => expect(read).toBeDefined());
