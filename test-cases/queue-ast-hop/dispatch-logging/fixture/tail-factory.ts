import { Queue, Worker } from "bullmq";

const queue = new Queue("tail-factory");
queue.add("send", {});
queue.add("invoice", {});
new Worker("tail-factory", async (job) => {
  if (job.name === "send") return send(job.data);
  getSink().debug(job.data);
});
