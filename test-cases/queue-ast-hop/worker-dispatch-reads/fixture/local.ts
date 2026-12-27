import { Worker } from "bullmq";

const process = (job) => new Handler(job);
new Worker("q", process);
