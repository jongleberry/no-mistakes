import { expect, test } from "vitest";
import { shortName } from "../src/paths.js";
test("formats an input path", () => expect(shortName("samples/example")).toBe("example"));
