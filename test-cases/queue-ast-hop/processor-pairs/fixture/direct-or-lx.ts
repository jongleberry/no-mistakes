import { Queue, Worker } from "bullmq";
function a(job) {
  return send(job.data);
}
import b from "./missing-b";
const queue = new Queue("direct-or-lx");
queue.add("send-email", {});
queue.add("send-digest", {});
queue.add("send-invoice", {});
new Worker("direct-or-lx", a || b);
