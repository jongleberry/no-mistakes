import { Queue, Worker } from "bullmq";
function b(job) {
  return send(job.data);
}
const queue = new Queue("const-or-il");
queue.add("send-email", {});
queue.add("send-digest", {});
queue.add("send-invoice", {});
const pick =
  (async (job) => {
    if (job.name === "send-digest") return send(job.data);
  }) || b;
new Worker("const-or-il", pick);
