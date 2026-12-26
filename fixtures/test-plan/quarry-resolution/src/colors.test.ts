import { expect, test } from "vitest";
import { tint } from "fog-pebble/colors";

test("colors", () => expect(tint).toBe(3));
