import { Queue, Worker } from "bullmq";
import a from "./all-a";
function b(job) {
  return send(job.data);
}
const queue = new Queue("const-coalesce-ul");
queue.add("send-email", {});
queue.add("send-digest", {});
queue.add("send-invoice", {});
const pick = a ?? b;
new Worker("const-coalesce-ul", pick);
