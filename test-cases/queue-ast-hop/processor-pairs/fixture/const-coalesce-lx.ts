import { Queue, Worker } from "bullmq";
function a(job) {
  return send(job.data);
}
import b from "./missing-b";
const queue = new Queue("const-coalesce-lx");
queue.add("send-email", {});
queue.add("send-digest", {});
queue.add("send-invoice", {});
const pick = a ?? b;
new Worker("const-coalesce-lx", pick);
