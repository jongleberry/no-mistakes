import { Queue, Worker } from "bullmq";
function a(job) {
  return send(job.data);
}
import b from "./all-b";
const queue = new Queue("direct-ternary-lu");
queue.add("send-email", {});
queue.add("send-digest", {});
queue.add("send-invoice", {});
new Worker("direct-ternary-lu", process.env.X ? a : b);
