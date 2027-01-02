import { Broadcast, BroadcastWorker } from "glide-mq";

export const orders = new Broadcast("orders");
new BroadcastWorker("orders", async (job) => {
  switch (job.name) {
    case "created":
      return job.data;
  }
});
