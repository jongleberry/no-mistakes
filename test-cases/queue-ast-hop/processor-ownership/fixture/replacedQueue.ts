import { Queue } from "bullmq";
const queue = new Queue("replaced");
queue.add("sync", {});
queue.add("import", {});
