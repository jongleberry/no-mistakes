import { Queue, Worker } from "bullmq";
function a(job) {
  return send(job.data);
}
const queue = new Queue("direct-coalesce-li");
queue.add("send-email", {});
queue.add("send-digest", {});
queue.add("send-invoice", {});
new Worker(
  "direct-coalesce-li",
  a ??
    (async (job) => {
      if (job.name === "send-digest") return send(job.data);
    }),
);
