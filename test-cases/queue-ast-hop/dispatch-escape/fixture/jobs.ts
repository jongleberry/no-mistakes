import { Queue, Worker } from "bullmq";
import process from "./processor";

const queue = new Queue("mail");
queue.add("send", {});
queue.add("invoice", {});
new Worker("mail", process);
