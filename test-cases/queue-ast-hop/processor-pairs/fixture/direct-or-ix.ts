import { Queue, Worker } from "bullmq";
import b from "./missing-b";
const queue = new Queue("direct-or-ix");
queue.add("send-email", {});
queue.add("send-digest", {});
queue.add("send-invoice", {});
new Worker(
  "direct-or-ix",
  (async (job) => {
    if (job.name === "send-digest") return send(job.data);
  }) || b,
);
