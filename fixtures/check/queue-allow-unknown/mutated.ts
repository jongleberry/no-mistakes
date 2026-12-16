import { Queue, Worker } from "bullmq";

const defaults = { attempts: 2, removeOnComplete: true, removeOnFail: false };
defaults.attempts = 3;
const jobs = new Queue("jobs", { defaultJobOptions: defaults });
new Worker("jobs", async () => {});
await jobs.add("send", {}, { removeOnComplete: true, removeOnFail: true });
