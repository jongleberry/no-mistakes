import { Queue, Worker } from "bullmq";
function a(job) {
  return send(job.data);
}
const queue = new Queue("const-ternary-li");
queue.add("send-email", {});
queue.add("send-digest", {});
queue.add("send-invoice", {});
const pick = process.env.X
  ? a
  : async (job) => {
      if (job.name === "send-digest") return send(job.data);
    };
new Worker("const-ternary-li", pick);
