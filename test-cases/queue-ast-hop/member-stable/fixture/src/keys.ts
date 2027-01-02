import { Queue, Worker } from "glide-mq";
const o = { q: new Queue("keys", {}) };
const k = process.env.KEY;
o["q"].add("key", {});
new Worker(o["q"].name, async () => {});
const owner = { q: new Queue("pull", {}) };

const { q } = owner;
q.add("pull", {});
new Worker(q.name, async () => {});
new Worker("keys", async (job) => {
  if (job.name === "key") return true;
});
