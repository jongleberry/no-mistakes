import { Queue, Worker } from "bullmq";
function a(job) {
  return send(job.data);
}
function b(job) {
  return send(job.data);
}
const queue = new Queue("const-or-ll");
queue.add("send-email", {});
queue.add("send-digest", {});
queue.add("send-invoice", {});
const pick = a || b;
new Worker("const-or-ll", pick);
