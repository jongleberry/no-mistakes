import { expect, test } from "vitest";
import { run, read } from "@thistle/sprig";
test("callback", () => expect(run(read)).toBeDefined());
