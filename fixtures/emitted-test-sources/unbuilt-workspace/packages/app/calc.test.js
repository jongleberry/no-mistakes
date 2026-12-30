import { double } from "@synth/lib/calc.js";
import { test } from "node:test";
import { strictEqual } from "node:assert";
test("double", () => strictEqual(double(2), 4));
