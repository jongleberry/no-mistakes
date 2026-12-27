import { Queue, Worker } from "bullmq";

const queue = new Queue("default-destructure");
queue.add("send", {});
queue.add("invoice", {});
new Worker("default-destructure", async (job) => {
  switch (job.name) {
    case "send":
      return handle(job.data);
    default: {
      const { id } = job.data;
      await save(id);
    }
  }
});
