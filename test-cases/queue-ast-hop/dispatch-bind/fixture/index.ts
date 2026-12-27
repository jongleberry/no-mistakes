import { Queue, Worker } from "bullmq";

const queue = new Queue("mail");
queue.add("send-email", {});
queue.add("send-invoice", {});

new Worker(
  "mail",
  async function (job) {
    switch (job.name) {
      case "send-email":
        return send(job);
    }
  }.bind(null),
);
