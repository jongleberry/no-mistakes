import { Queue, Worker } from "bullmq";
import { SEND } from "./names";

const queue = new Queue("dynamic-import");
queue.add("send", {});
queue.add("invoice", {});
new Worker("dynamic-import", async (job) => {
  if (job.name === SEND) return handle(job.data);
  void import("./names");
});
