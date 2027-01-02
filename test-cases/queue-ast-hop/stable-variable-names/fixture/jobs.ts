import { Queue, FlowProducer, Worker } from "glide-mq";

var queueName = "emails";
let direct = "send";
var bulk = "batch";
let flow = "child";
var scheduled = "nightly";
const queue = new Queue(queueName, {});
queue.add(direct, {}, { deduplication: { id: direct, mode: "debounce", ttl: 5000 } });
queue.addBulk([{ name: bulk, data: {} }]);
const producer = new FlowProducer();
producer.add({ name: flow, queueName, data: {} });
queue.upsertJobScheduler("daily", { every: 60000 }, { name: scheduled, data: {} });
new Worker(queueName, async (job) => {
  if (job.name === direct) return 1;
  if (job.name === bulk) return 2;
  if (job.name === flow) return 3;
  if (job.name === scheduled) return 4;
});
