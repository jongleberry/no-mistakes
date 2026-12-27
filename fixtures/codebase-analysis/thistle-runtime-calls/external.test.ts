import { expect, test } from "vitest";
import { enumerate } from "@thistle/sprig";
import { readdirSync } from "node:fs";
test("callback", () => expect(enumerate(readdirSync)).toBeDefined());
