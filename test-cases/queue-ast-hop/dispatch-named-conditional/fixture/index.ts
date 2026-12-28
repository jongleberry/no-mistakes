import { Queue, Worker } from "bullmq";

const queue = new Queue("mail");
queue.add("send-email", {});
queue.add("send-invoice", {});

const callback = async (job) => {
  switch (job.name) {
    case "send-email":
      return send(job);
  }
};
new Worker("mail", flag ? callback : other);
