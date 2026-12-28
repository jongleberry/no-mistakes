import { Queue, Worker } from "bullmq";
import a from "./email";
const queue = new Queue("const-ternary-fi");
queue.add("send-email", {});
queue.add("send-digest", {});
queue.add("send-invoice", {});
const pick = process.env.X
  ? a
  : async (job) => {
      if (job.name === "send-digest") return send(job.data);
    };
new Worker("const-ternary-fi", pick);
