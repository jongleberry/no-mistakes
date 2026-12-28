import { Queue, Worker } from "bullmq";
function a(job) {
  return send(job.data);
}
function b(job) {
  return send(job.data);
}
const queue = new Queue("const-ternary-ll");
queue.add("send-email", {});
queue.add("send-digest", {});
queue.add("send-invoice", {});
const pick = process.env.X ? a : b;
new Worker("const-ternary-ll", pick);
