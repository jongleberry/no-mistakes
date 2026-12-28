import { Queue, Worker } from "bullmq";

const queue = new Queue("default-union");
queue.add("send", {});
queue.add("invoice", {});
queue.add("retry", {});
new Worker("default-union", async (job) => {
  switch (job.name) {
    case "send":
      return handle(job.data);
    default: {
      if (job.name === "send" || job.name === "retry") return job.id;
    }
  }
});
