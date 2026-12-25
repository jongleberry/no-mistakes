import { Worker } from "bullmq";

export const parcelWorker = new Worker("parcels", async () => {});
export const returnWorker = new Worker("returns", async () => {});
