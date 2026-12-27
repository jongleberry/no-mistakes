import { Queue, Worker } from "bullmq";
import a from "./email";
function b(job) {
  return send(job.data);
}
const queue = new Queue("direct-or-fl");
queue.add("send-email", {});
queue.add("send-digest", {});
queue.add("send-invoice", {});
new Worker("direct-or-fl", a || b);
