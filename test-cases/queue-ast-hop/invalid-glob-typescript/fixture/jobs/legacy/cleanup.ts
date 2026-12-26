import { Worker } from "bullmq";

export const cleanup = new Worker("cleanup", async () => {});
