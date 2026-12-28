import { Queue, Worker } from "bullmq";
import { SEND } from "./names";

const queue = new Queue("void");
queue.add("send", {});
queue.add("invoice", {});
new Worker("void", async (job) => {
  if (job.name === SEND) return handle(job.data);
  void (enabled && save(job.data));
});
