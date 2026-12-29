import { Queue } from "bullmq";
const queue = new Queue("stable");
queue.add("sync", {});
queue.add("import", {});
