import { expect, test } from "vitest";
import * as archive from "../src/archive.js";
test("names the archive", () => expect(archive.zipName("notes")).toBe("notes.zip"));
