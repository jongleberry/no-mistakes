import { Queue, Worker } from "bullmq";
import a from "./missing-a";
const queue = new Queue("const-coalesce-xi");
queue.add("send-email", {});
queue.add("send-digest", {});
queue.add("send-invoice", {});
const pick =
  a ??
  (async (job) => {
    if (job.name === "send-digest") return send(job.data);
  });
new Worker("const-coalesce-xi", pick);
