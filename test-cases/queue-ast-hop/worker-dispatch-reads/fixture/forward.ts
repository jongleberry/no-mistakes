import { Worker } from "bullmq";

new Worker("q", (job) => dispatch(job));
