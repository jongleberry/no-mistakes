import { Queue, Worker } from "bullmq";

const queue = new Queue("guard-literal");
queue.add("send", {});
queue.add("invoice", {});
new Worker("guard-literal", async (job) => {
  if (job.data.env !== "prod") return;
  if (job.name === "send") return handle(job.data);
  return save(job.data);
});
