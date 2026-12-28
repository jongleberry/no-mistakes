import { Queue, Worker } from "bullmq";
const queue = new Queue("direct-coalesce-ii");
queue.add("send-email", {});
queue.add("send-digest", {});
queue.add("send-invoice", {});
new Worker(
  "direct-coalesce-ii",
  (async (job) => {
    if (job.name === "send-digest") return send(job.data);
  }) ??
    (async (job) => {
      if (job.name === "send-digest") return send(job.data);
    }),
);
