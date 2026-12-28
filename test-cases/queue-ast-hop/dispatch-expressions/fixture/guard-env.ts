import { Queue, Worker } from "bullmq";
import { SEND } from "./names";

const queue = new Queue("guard-env");
queue.add("send", {});
queue.add("invoice", {});
new Worker("guard-env", async (job) => {
  if (job.data.env !== "prod") return;
  if (job.name === SEND) return handle(job.data);
  return save(job.data);
});
