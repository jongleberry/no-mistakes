import { expect, test } from "vitest";
import { tint } from "fog-petal/colors";

test("petal", () => expect(tint).toBe(3));
