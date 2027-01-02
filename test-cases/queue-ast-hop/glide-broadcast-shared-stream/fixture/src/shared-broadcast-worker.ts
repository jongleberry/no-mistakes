import { BroadcastWorker } from "glide-mq";

new BroadcastWorker("shared", async (job) => job.data, {
  subscription: "shared-broadcast",
  subjects: ["shared.job"],
});
