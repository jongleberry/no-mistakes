import { Queue, Worker } from "bullmq";
import { process } from "./named-ignore-processor";

const queue = new Queue("named-ignore");
queue.add("send", {});
queue.add("invoice", {});
new Worker("named-ignore", process);
