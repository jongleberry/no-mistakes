import { strictEqual } from "node:assert";
import { test } from "node:test";
import { hidden } from "../dist/generated/hidden.js";

test("hidden", () => strictEqual(hidden(2), 1));
