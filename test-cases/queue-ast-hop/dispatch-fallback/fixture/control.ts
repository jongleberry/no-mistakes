import { Queue, Worker } from "bullmq";

const queue = new Queue("control");
queue.add("invoice", {});
new Worker("control", async (job) => save(job.data));
