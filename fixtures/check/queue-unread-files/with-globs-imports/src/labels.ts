import { Queue, Worker } from "bullmq";
import { printLabel } from "./processors/labels";

export const labelsQueue = new Queue("labels");

export const addLabel = (id: string) => labelsQueue.add("label", { id }, { attempts: 2 });

export const labelsWorker = new Worker("labels", printLabel);
