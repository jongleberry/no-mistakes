import { createDynamicOrderWorker } from "./worker-factory";

createDynamicOrderWorker("events", async (job) => job.data);
