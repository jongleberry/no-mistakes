import { Queue, Worker } from "bullmq";
import a from "./email";
function b(job) {
  return send(job.data);
}
const queue = new Queue("direct-ternary-fl");
queue.add("send-email", {});
queue.add("send-digest", {});
queue.add("send-invoice", {});
new Worker("direct-ternary-fl", process.env.X ? a : b);
