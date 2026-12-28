import { Queue, Worker } from "bullmq";
import { SEND } from "./names";

const queue = new Queue("both");
queue.add("send", {});
queue.add("invoice", {});
new Worker("both", async (job) => {
  if (job.name === SEND) return handle(job.data);
  void (enabled ? save(job.data) : backup(job.data));
});
