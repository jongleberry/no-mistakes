import { Queue, Worker } from "bullmq";
function a(job) {
  return send(job.data);
}
import b from "./missing-b";
const queue = new Queue("const-ternary-lx");
queue.add("send-email", {});
queue.add("send-digest", {});
queue.add("send-invoice", {});
const pick = process.env.X ? a : b;
new Worker("const-ternary-lx", pick);
