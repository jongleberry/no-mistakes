import { Queue, Worker } from "bullmq";
import b from "./email";
const queue = new Queue("const-coalesce-if");
queue.add("send-email", {});
queue.add("send-digest", {});
queue.add("send-invoice", {});
const pick =
  (async (job) => {
    if (job.name === "send-digest") return send(job.data);
  }) ?? b;
new Worker("const-coalesce-if", pick);
