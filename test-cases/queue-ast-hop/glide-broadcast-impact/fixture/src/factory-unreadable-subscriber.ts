import { createWorker } from "./worker-factory";

declare const factoryOptions: object;

createWorker("events", async (job) => job.data, factoryOptions);
