import { strictEqual } from "node:assert";
import { test } from "node:test";
import { generated } from "../dist/build/generated.js";

test("generated", () => strictEqual(generated(2), 6));
