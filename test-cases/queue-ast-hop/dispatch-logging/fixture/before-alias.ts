import { Queue, Worker } from "bullmq";

const queue = new Queue("before-alias");
queue.add("send", {});
queue.add("invoice", {});
new Worker("before-alias", async (job) => {
  const data = job.data;
  log(data);
  if (job.name === "send") return send(job.data);
});
