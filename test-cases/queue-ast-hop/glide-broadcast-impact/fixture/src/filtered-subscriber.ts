import { BroadcastWorker } from "glide-mq";
import { AUDIT_SUBJECT } from "./subject-patterns";

new BroadcastWorker("events", async (job) => job.data, {
  subscription: "filtered",
  subjects: ["orders.*", AUDIT_SUBJECT],
});
