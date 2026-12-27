import { Queue, Worker } from "bullmq";
function a(job) {
  return send(job.data);
}
import b from "./email";
const queue = new Queue("const-or-lf");
queue.add("send-email", {});
queue.add("send-digest", {});
queue.add("send-invoice", {});
const pick = a || b;
new Worker("const-or-lf", pick);
