import { readdirSync } from "node:fs";
import { test } from "vitest";
import { fileURLToPath } from "../src/redirected-url.js";

test("an imported URL conversion lookalike can return a live directory", () => {
  readdirSync(fileURLToPath(new URL("../assets/migrations", import.meta.url)));
});
