import { BroadcastWorker } from "glide-mq";

new BroadcastWorker("events", async (job) => job.data, {
  subscription: "unfiltered",
});
