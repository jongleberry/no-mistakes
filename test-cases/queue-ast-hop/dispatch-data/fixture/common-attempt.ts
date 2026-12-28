import { Queue, Worker } from "bullmq";

const queue = new Queue("common-attempt");
queue.add("send", {});
queue.add("invoice", {});
new Worker("common-attempt", async (job) => {
  if (job.name === "send") return handle(job.data);
  try {
    await save(job.data);
  } catch (e) {
    log(e);
  }
});
