import { Queue, Worker } from "bullmq";
import a from "./email";
const queue = new Queue("direct-ternary-fi");
queue.add("send-email", {});
queue.add("send-digest", {});
queue.add("send-invoice", {});
new Worker(
  "direct-ternary-fi",
  process.env.X
    ? a
    : async (job) => {
        if (job.name === "send-digest") return send(job.data);
      },
);
