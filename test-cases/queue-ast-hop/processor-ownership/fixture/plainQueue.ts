import { Queue } from "bullmq";
const queue = new Queue("plain");
queue.add("sync", {});
queue.add("import", {});
