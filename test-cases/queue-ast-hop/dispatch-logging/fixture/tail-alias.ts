import { Queue, Worker } from "bullmq";

const queue = new Queue("tail-alias");
queue.add("send", {});
queue.add("invoice", {});
new Worker("tail-alias", async (job) => {
  if (job.name === "send") return send(job.data);
  const data = job.data;
  log(data);
});
