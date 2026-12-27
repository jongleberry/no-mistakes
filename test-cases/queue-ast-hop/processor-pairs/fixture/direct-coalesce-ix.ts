import { Queue, Worker } from "bullmq";
import b from "./missing-b";
const queue = new Queue("direct-coalesce-ix");
queue.add("send-email", {});
queue.add("send-digest", {});
queue.add("send-invoice", {});
new Worker(
  "direct-coalesce-ix",
  (async (job) => {
    if (job.name === "send-digest") return send(job.data);
  }) ?? b,
);
