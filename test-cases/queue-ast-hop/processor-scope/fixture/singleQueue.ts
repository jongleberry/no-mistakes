import { Queue } from "bullmq";
const queue = new Queue("single");
queue.add("sync", {});
queue.add("import", {});
