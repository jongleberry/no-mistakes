import { Queue, Worker } from "bullmq";

const queue = new Queue("mail");
queue.add("send-email", {});
queue.add("send-invoice", {});

new Worker(
  "mail",
  flag
    ? async (job) => {
        switch (job.name) {
          case "send-email":
            return send(job);
        }
      }
    : other,
);
