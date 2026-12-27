import { Queue, Worker } from "bullmq";
function a(job) {
  return send(job.data);
}
const queue = new Queue("const-coalesce-li");
queue.add("send-email", {});
queue.add("send-digest", {});
queue.add("send-invoice", {});
const pick =
  a ??
  (async (job) => {
    if (job.name === "send-digest") return send(job.data);
  });
new Worker("const-coalesce-li", pick);
