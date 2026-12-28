import { Queue, Worker } from "bullmq";

const queue = new Queue("else-attempt");
queue.add("send", {});
queue.add("invoice", {});
new Worker("else-attempt", async (job) => {
  if (job.name === "send") return handle(job.data);
  else {
    try {
      await save(job.data);
    } catch (e) {
      log(e);
    }
  }
});
