import { createWorker } from "./factory";

createWorker("events", async (job) => job.data, {}, { subjects: ["orders.*"] });
