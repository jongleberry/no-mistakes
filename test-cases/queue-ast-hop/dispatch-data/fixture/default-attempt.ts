import { Queue, Worker } from "bullmq";

const queue = new Queue("default-attempt");
queue.add("send", {});
queue.add("invoice", {});
new Worker("default-attempt", async (job) => {
  switch (job.name) {
    case "send":
      return handle(job.data);
    default: {
      try {
        await save(job.data);
      } catch (e) {
        log(e);
      }
    }
  }
});
