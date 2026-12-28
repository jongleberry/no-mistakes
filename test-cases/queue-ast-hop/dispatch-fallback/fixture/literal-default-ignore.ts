import { Queue, Worker } from "bullmq";

const queue = new Queue("literal-default-ignore");
queue.add("send-email", {});
queue.add("send-digest", {});
queue.add("send-invoice", {});
new Worker("literal-default-ignore", async (job) => {
  switch (job.name) {
    case "send-email":
      return send(job.data);
    default: {
    }
  }
});
