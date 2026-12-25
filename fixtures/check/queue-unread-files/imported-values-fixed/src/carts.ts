import { sweepCarts } from "@shop/cleanup";
import { Queue, Worker } from "glide-mq";
import { DAILY_KEY, HOURLY_KEY } from "./legacy/ordering-keys";

export const cartQueue = new Queue("carts");

export async function schedule() {
  await cartQueue.add("daily", {}, { attempts: 1, ordering: { key: DAILY_KEY } });
  await cartQueue.add("hourly", {}, { attempts: 1, ordering: { key: HOURLY_KEY } });
}

export const worker = new Worker("carts", async (job) => {
  switch (job.name) {
    case "daily":
    case "hourly":
      return sweepCarts();
  }
});
