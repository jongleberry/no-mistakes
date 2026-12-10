import { test } from "vitest";
import { formatFile } from "../src/paths.js";
test("formats a file name", () => formatFile("notes.txt"));
