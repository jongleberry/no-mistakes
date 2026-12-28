import { Queue, Worker } from "bullmq";

const queue = new Queue("else-save");
queue.add("send", {});
queue.add("invoice", {});
new Worker("else-save", async (job) => {
  if (job.name === "send") return send(job.data);
  else {
    save(job.data);
  }
});
