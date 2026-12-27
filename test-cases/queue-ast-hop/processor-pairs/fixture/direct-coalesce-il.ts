import { Queue, Worker } from "bullmq";
function b(job) {
  return send(job.data);
}
const queue = new Queue("direct-coalesce-il");
queue.add("send-email", {});
queue.add("send-digest", {});
queue.add("send-invoice", {});
new Worker(
  "direct-coalesce-il",
  (async (job) => {
    if (job.name === "send-digest") return send(job.data);
  }) ?? b,
);
