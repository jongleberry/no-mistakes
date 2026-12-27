import { test } from "vitest";

test("safe", () => {}, 60_000);
test("unsafe", async ({ browser }) => browser.newPage(), 60_000);
