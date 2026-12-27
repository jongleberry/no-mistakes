import { Queue, Worker } from "bullmq";
import b from "./missing-b";
const queue = new Queue("const-coalesce-ix");
queue.add("send-email", {});
queue.add("send-digest", {});
queue.add("send-invoice", {});
const pick =
  (async (job) => {
    if (job.name === "send-digest") return send(job.data);
  }) ?? b;
new Worker("const-coalesce-ix", pick);
