import { expect, test } from "vitest";
import { count } from "../count";

test("items", () => expect(count).toBeGreaterThan(0));
