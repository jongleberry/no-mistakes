import { expect, test } from "vitest";
import { tint } from "moss-petal/colors";

test("clean", () => expect(tint).toBe(3));
