import { readdir } from "node:fs/promises";
import { test } from "vitest";

test("discovers shipped catalog inputs", () => readdir(new URL("../resources/catalog/", import.meta.url)));
