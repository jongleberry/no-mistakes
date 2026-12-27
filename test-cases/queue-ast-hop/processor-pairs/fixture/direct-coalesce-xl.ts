import { Queue, Worker } from "bullmq";
import a from "./missing-a";
function b(job) {
  return send(job.data);
}
const queue = new Queue("direct-coalesce-xl");
queue.add("send-email", {});
queue.add("send-digest", {});
queue.add("send-invoice", {});
new Worker("direct-coalesce-xl", a ?? b);
