import { createOrderWorker } from "./worker-factory";

createOrderWorker("events", async (job) => job.data);
