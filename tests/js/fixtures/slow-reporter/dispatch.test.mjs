import { setTimeout } from "node:timers/promises";
import { test } from "vitest";

test("pending bundle", async () => {
  // Keep the case active past the coordinator's five-second threshold.
  await setTimeout(7000);
  process.stderr.write("bundle finished\n");
}, 10000);
