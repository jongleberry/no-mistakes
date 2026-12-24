import { test } from "vitest";
import { load } from "../tools/generated/helper";

test("loads through a tool helper", async () => {
  await load();
});
