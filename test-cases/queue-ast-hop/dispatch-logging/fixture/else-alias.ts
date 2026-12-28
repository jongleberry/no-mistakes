import { Queue, Worker } from "bullmq";

const queue = new Queue("else-alias");
queue.add("send", {});
queue.add("invoice", {});
new Worker("else-alias", async (job) => {
  if (job.name === "send") return send(job.data);
  else {
    const data = job.data;
    log(data);
  }
});
