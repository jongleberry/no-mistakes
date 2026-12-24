import { test } from "vitest";
import { load } from "../src/loader";

test("loads", async () => {
  await load();
});
