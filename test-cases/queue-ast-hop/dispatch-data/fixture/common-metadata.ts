import { Queue, Worker } from "bullmq";

const queue = new Queue("common-metadata");
queue.add("send", {});
queue.add("invoice", {});
new Worker("common-metadata", async (job) => {
  if (job.name === "send") return handle(job.data);
  console.log(job.name, job.id);
});
