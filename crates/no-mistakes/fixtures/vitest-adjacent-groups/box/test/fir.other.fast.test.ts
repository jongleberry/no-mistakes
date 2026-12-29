import { expect, test } from "vitest";
import { seed } from "../../seed";

test("seed", () => expect(seed).toBe(7));
