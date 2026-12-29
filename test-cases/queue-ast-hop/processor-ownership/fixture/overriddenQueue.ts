import { Queue } from "bullmq";
const queue = new Queue("overridden");
queue.add("sync", {});
queue.add("import", {});
