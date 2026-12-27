import { Queue, Worker } from "bullmq";

const queue = new Queue("else-destructure");
queue.add("send", {});
queue.add("invoice", {});
new Worker("else-destructure", async (job) => {
  if (job.name === "send") return handle(job.data);
  else {
    const { id } = job.data;
    await save(id);
  }
});
