import { expect, test } from "vitest";
import path from "../src/inbox.js";

test("has an inbox path", () => expect(path.basename("fixtures/inbox")).toBe("inbox"));
