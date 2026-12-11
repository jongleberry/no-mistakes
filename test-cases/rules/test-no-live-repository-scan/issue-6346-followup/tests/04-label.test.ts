import { expect, test } from "vitest";
import * as bundle from "../src/bundle.js";
test("uses the extension", () => expect(bundle.bundleLabel("sample")).toBe("sample.bundle"));
