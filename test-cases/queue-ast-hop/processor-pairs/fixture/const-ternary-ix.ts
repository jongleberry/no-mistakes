import { Queue, Worker } from "bullmq";
import b from "./missing-b";
const queue = new Queue("const-ternary-ix");
queue.add("send-email", {});
queue.add("send-digest", {});
queue.add("send-invoice", {});
const pick = process.env.X
  ? async (job) => {
      if (job.name === "send-digest") return send(job.data);
    }
  : b;
new Worker("const-ternary-ix", pick);
