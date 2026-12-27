import { expect, test } from "vitest";
import { Scanner } from "@thistle/sprig";
test("static", () => expect(Scanner.read()).toBeDefined());
