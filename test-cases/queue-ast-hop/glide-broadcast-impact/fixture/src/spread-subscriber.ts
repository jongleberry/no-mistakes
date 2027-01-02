import { BroadcastWorker } from "glide-mq";

declare const options: unknown[];

new BroadcastWorker("events", async (job) => job.data, ...options);
