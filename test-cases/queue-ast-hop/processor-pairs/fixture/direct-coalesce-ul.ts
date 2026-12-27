import { Queue, Worker } from "bullmq";
import a from "./all-a";
function b(job) {
  return send(job.data);
}
const queue = new Queue("direct-coalesce-ul");
queue.add("send-email", {});
queue.add("send-digest", {});
queue.add("send-invoice", {});
new Worker("direct-coalesce-ul", a ?? b);
