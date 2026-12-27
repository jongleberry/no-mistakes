import { Worker } from "bullmq";

new Worker("q", (job) => send(job["data"]));
