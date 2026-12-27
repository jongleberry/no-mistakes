import { Queue, Worker } from "bullmq";
function a(job) {
  return send(job.data);
}
import b from "./email";
const queue = new Queue("direct-ternary-lf");
queue.add("send-email", {});
queue.add("send-digest", {});
queue.add("send-invoice", {});
new Worker("direct-ternary-lf", process.env.X ? a : b);
