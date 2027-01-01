import { BroadcastWorker } from "glide-mq";
import { AUDIT_SUBJECT, ORDER_SUBJECT } from "./subject-patterns";

new BroadcastWorker("events", async (job) => job.data, {
  subscription: "filtered",
  subjects: [ORDER_SUBJECT, AUDIT_SUBJECT],
});
