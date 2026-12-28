import { Queue, Worker } from "bullmq";
import { SEND } from "./names";

const queue = new Queue("object");
queue.add("send", {});
queue.add("invoice", {});
new Worker("object", async (job) => {
  if (job.name === SEND) return handle(job.data);
  const result = { ok: enabled && save(job.data) };
});
