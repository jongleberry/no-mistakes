import { Queue } from "bullmq";
const queue = new Queue("deps");
queue.add("sync", {});
queue.add("import", {});
