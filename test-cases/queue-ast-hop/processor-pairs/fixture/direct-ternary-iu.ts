import { Queue, Worker } from "bullmq";
import b from "./all-b";
const queue = new Queue("direct-ternary-iu");
queue.add("send-email", {});
queue.add("send-digest", {});
queue.add("send-invoice", {});
new Worker(
  "direct-ternary-iu",
  process.env.X
    ? async (job) => {
        if (job.name === "send-digest") return send(job.data);
      }
    : b,
);
