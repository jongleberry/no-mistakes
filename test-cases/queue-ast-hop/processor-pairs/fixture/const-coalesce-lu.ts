import { Queue, Worker } from "bullmq";
function a(job) {
  return send(job.data);
}
import b from "./all-b";
const queue = new Queue("const-coalesce-lu");
queue.add("send-email", {});
queue.add("send-digest", {});
queue.add("send-invoice", {});
const pick = a ?? b;
new Worker("const-coalesce-lu", pick);
