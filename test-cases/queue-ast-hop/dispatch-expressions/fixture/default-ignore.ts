import { Queue, Worker } from "bullmq";
import process from "./default-ignore-processor";

const queue = new Queue("default-ignore");
queue.add("send", {});
queue.add("invoice", {});
new Worker("default-ignore", process);
