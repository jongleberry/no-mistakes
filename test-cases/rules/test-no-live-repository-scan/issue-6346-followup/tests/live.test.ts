import { readdir } from "node:fs/promises";
import { test } from "vitest";

test("reads a repository directory", () => readdir(new URL("../src/", import.meta.url)));
