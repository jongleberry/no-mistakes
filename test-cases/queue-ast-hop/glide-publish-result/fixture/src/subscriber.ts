import { BroadcastWorker } from "glide-mq";

new BroadcastWorker("orders", async (job) => {
  switch (job.name) {
    case "created":
    case "paid":
    case "deleted":
      return job.data;
  }
});
