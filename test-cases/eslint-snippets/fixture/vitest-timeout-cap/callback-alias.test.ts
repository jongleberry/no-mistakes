import { expect, test } from "vitest";

const check = () => expect(2 + 2).toBe(4);
const alias = check;
test("addition", alias, 1000);
