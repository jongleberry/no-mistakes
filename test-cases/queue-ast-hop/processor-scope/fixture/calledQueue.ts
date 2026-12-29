import { Queue } from "bullmq";
const queue = new Queue("called");
queue.add("sync", {});
queue.add("import", {});
