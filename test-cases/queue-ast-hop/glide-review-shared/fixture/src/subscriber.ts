import { createWorker } from "worker-package";

createWorker("events", async (job) => job.data);
