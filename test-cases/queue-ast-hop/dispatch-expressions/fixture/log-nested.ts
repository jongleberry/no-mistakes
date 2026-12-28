import { Queue, Worker } from "bullmq";
import { SEND } from "./names";

const queue = new Queue("log-nested");
queue.add("send", {});
queue.add("invoice", {});
new Worker("log-nested", async (job) => {
  if (job.name === SEND) return handle(job.data);
  console.log(enabled && save(job.data));
});
