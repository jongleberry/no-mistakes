import { Queue, Worker } from "bullmq";
let changed = "first";
var name = "queue";
changed = process.env.JOB;
name = process.env.QUEUE;
const queue = new Queue(name, {});
queue.add(changed, {});
new Worker(name, async () => {});
