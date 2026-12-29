import { equal } from "node:assert/strict";
import { test } from "node:test";
import { sum } from "./math.mjs";

test("sum", () => equal(sum(1, 2), 3));
