import { expect, test } from "vitest";
import inboxLabel from "../src/options.js";
test("trims the label", () => expect(inboxLabel(" inbox ")).toBe("inbox"));
