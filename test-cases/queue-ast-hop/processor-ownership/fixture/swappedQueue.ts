import { Queue } from "bullmq";
const queue = new Queue("swapped");
queue.add("sync", {});
queue.add("import", {});
