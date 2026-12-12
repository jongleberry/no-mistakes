import { readdirSync } from "node:fs";
import { test } from "vitest";

test("enumerates the checkout", () => readdirSync(process.cwd()));
