import { Queue, Worker } from "bullmq";
function a(job) {
  return send(job.data);
}
const queue = new Queue("direct-or-li");
queue.add("send-email", {});
queue.add("send-digest", {});
queue.add("send-invoice", {});
new Worker(
  "direct-or-li",
  a ||
    (async (job) => {
      if (job.name === "send-digest") return send(job.data);
    }),
);
