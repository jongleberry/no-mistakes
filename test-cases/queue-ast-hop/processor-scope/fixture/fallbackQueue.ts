import { Queue } from "bullmq";
const queue = new Queue("fallback");
queue.add("sync", {});
queue.add("import", {});
