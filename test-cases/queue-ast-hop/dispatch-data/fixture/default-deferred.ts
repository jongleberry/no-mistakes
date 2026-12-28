import { Queue, Worker } from "bullmq";

const queue = new Queue("default-deferred");
queue.add("send", {});
queue.add("invoice", {});
new Worker("default-deferred", async (job) => {
  switch (job.name) {
    case "send":
      return handle(job.data);
    default: {
      const later = () => save(job.data);
    }
  }
});
