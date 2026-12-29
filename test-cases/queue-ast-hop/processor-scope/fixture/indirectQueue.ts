import { Queue } from "bullmq";
const queue = new Queue("indirect");
queue.add("sync", {});
queue.add("import", {});
