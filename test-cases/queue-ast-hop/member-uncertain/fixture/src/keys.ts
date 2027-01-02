import { Queue, Worker } from "glide-mq";
const o = { q: new Queue("keys", {}) };
const k = process.env.KEY;
o[k].add("key", {});
new Worker(o[k].name, async () => {});
const owner = { q: new Queue("pull", {}) };
owner.q = new Queue("changed", {});
const { q } = owner;
q.add("pull", {});
new Worker(q.name, async () => {});
new Worker("keys", async (job) => {
  if (job.name === "key") return true;
});
