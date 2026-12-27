import { Queue, Worker } from "bullmq";
function a(job) {
  return send(job.data);
}
function b(job) {
  return send(job.data);
}
const queue = new Queue("direct-ternary-ll");
queue.add("send-email", {});
queue.add("send-digest", {});
queue.add("send-invoice", {});
new Worker("direct-ternary-ll", process.env.X ? a : b);
