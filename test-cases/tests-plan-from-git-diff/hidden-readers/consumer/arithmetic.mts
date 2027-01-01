import { sum } from "@sample/math";
import { expect, test } from "vitest";

test("addition", () => expect(sum(2, 3)).toBe(5));
