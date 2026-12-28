import { Queue, Worker } from "bullmq";

const handle = async (job) => send(job.data);
const a = new Queue("a");
const b = new Queue("b");
a.add("one", {});
b.add("two", {});
new Worker("a", handle);
new Worker("b", handle);
