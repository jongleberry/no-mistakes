import { Queue, Worker } from "bullmq";
function a(job) {
  return send(job.data);
}
import b from "./all-b";
const queue = new Queue("direct-coalesce-lu");
queue.add("send-email", {});
queue.add("send-digest", {});
queue.add("send-invoice", {});
new Worker("direct-coalesce-lu", a ?? b);
