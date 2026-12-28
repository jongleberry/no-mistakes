import { Queue, Worker } from "bullmq";
import a from "./email";
function b(job) {
  return send(job.data);
}
const queue = new Queue("const-ternary-fl");
queue.add("send-email", {});
queue.add("send-digest", {});
queue.add("send-invoice", {});
const pick = process.env.X ? a : b;
new Worker("const-ternary-fl", pick);
