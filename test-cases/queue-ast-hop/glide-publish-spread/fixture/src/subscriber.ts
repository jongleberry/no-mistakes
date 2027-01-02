import { createWorker } from "./factory";

createWorker("orders", async (job) => job.data, { subjects: ["created"] });
