import { Queue, Worker } from "bullmq";
import a from "./missing-a";
function b(job) {
  return send(job.data);
}
const queue = new Queue("const-or-xl");
queue.add("send-email", {});
queue.add("send-digest", {});
queue.add("send-invoice", {});
const pick = a || b;
new Worker("const-or-xl", pick);
