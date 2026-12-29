import { Queue } from "bullmq";
const queue = new Queue("filter");
queue.add("sync", {});
queue.add("import", {});
