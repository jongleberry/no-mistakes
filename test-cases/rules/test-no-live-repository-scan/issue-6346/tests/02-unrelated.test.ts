import { expect, test } from "vitest";
import displayName from "../src/options.js";
test("displays the name", () => expect(displayName("notes")).toBe("NOTES"));
