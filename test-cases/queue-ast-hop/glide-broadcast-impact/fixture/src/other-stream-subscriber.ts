import { BroadcastWorker } from "glide-mq";
import { ORDER_SUBJECT } from "./subject-patterns";

new BroadcastWorker("other-events", async (job) => job.data, {
  subscription: "other-stream",
  subjects: [ORDER_SUBJECT],
});
