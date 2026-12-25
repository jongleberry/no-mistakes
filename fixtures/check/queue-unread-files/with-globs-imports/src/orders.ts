import { Queue, Worker } from "bullmq";
import { log } from "@shop/log";
import { PLACE } from "./job-names";

export const ordersQueue = new Queue("orders");

export const placeOrder = (id: string) => ordersQueue.add(PLACE, { id });

export const ordersWorker = new Worker("orders", async (job) => {
  log.info(job.name);
  switch (job.name) {
    case "place":
      return job.data.id;
  }
});
