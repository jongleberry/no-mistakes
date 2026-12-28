import { Queue, Worker } from "bullmq";
import { process } from "./named-save-processor";

const queue = new Queue("named-save");
queue.add("send", {});
queue.add("invoice", {});
new Worker("named-save", process);
