import { expect, test } from "vitest";
import { run, quiet } from "@thistle/sprig";
test("callback", () => expect(run(quiet)).toBeDefined());
