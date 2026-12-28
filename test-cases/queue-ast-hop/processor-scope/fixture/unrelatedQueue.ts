import { Queue } from "bullmq";
const queue = new Queue("unrelated");
queue.add("sync", {});
queue.add("import", {});
