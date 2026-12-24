import { test } from "vitest";
import { load } from "../src/generated/helper";

test("loads through a generated helper", async () => {
  await load();
});
