import { Queue, Worker } from "bullmq";
import b from "./all-b";
const queue = new Queue("direct-coalesce-iu");
queue.add("send-email", {});
queue.add("send-digest", {});
queue.add("send-invoice", {});
new Worker(
  "direct-coalesce-iu",
  (async (job) => {
    if (job.name === "send-digest") return send(job.data);
  }) ?? b,
);
