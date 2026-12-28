import { Queue, Worker } from "bullmq";

const queue = new Queue("else-metadata");
queue.add("send", {});
queue.add("invoice", {});
new Worker("else-metadata", async (job) => {
  if (job.name === "send") return handle(job.data);
  else {
    console.log(job.name, job.id);
  }
});
