import { Worker } from "bullmq";

new Worker("q", wrap(async (job) => send(job.data)));
