import { Queue } from "bullmq";
const queue = new Queue("unused");
queue.add("sync", {});
queue.add("import", {});
