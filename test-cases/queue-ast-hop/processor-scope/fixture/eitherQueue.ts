import { Queue } from "bullmq";
const queue = new Queue("either");
queue.add("sync", {});
queue.add("import", {});
