import { Queue, Worker } from "bullmq";

const queue = new Queue("default-field");
queue.add("send", {});
queue.add("invoice", {});
new Worker("default-field", async (job) => {
  switch (job.name) {
    case "send":
      return handle(job.data);
    default: {
      return save(job.data.id);
    }
  }
});
