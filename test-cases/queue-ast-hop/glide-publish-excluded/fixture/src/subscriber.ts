import { createWorker } from "./missing";

createWorker("events", async (job) => job.data);
