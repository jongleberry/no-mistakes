import { Queue, Worker } from "bullmq";

const queue = new Queue("else-factory");
queue.add("send", {});
queue.add("invoice", {});
new Worker("else-factory", async (job) => {
  if (job.name === "send") return send(job.data);
  else {
    getSink().debug(job.data);
  }
});
