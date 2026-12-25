import { Queue } from "bullmq";

const jobsQueue = new Queue("jobs");

export { jobsQueue as default };
