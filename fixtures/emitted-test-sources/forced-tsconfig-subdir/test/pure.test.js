import { strictEqual } from "node:assert";
import { test } from "node:test";
import { pure } from "../dist/pure.js";

test("pure", () => strictEqual(pure(1), 2));
