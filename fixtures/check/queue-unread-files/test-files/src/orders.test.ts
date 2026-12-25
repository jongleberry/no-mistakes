import { Queue } from "bullmq";
import { test } from "vitest";

test("places an order", async () => {
  await new Queue("orders").add("place", {
});
