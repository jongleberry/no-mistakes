import { Queue, Worker } from "bullmq";
import process from "./default-save-processor";

const queue = new Queue("default-save");
queue.add("send", {});
queue.add("invoice", {});
new Worker("default-save", process);
