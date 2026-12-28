import { Worker } from "bullmq";

new Worker("q", async (job) => send(job.data));
