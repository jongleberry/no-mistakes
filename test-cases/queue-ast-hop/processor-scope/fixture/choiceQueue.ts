import { Queue } from "bullmq";
const queue = new Queue("choice");
queue.add("sync", {});
queue.add("import", {});
