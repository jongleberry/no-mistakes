import { Queue, Worker } from "bullmq";

const guardQueue = new Queue("guard");
guardQueue.add("email", {});
guardQueue.add("invoice", {});
new Worker("guard", async (job) => {
  if (job.name !== "email") return;
  await send(job);
});
const groupQueue = new Queue("group");
groupQueue.add("email", {});
groupQueue.add("invoice", {});
new Worker("group", async (job) => {
  switch (job.name) {
    case "email":
    case "sms":
      return send(job);
  }
});
const chainQueue = new Queue("chain");
chainQueue.add("email", {});
chainQueue.add("invoice", {});
new Worker("chain", async (job) => {
  if (job.name === "email") {
    const { data } = job;
    send(data);
  } else if (job.name === "sms") {
    send(job);
  }
});
const beforeQueue = new Queue("before");
beforeQueue.add("email", {});
beforeQueue.add("invoice", {});
new Worker("before", (job) => {
  send(job);
  if (job.name === "email") return;
});
const afterQueue = new Queue("after");
afterQueue.add("email", {});
afterQueue.add("invoice", {});
new Worker("after", (job) => {
  if (job.name === "email") send(job);
  send(job);
});
const fallbackQueue = new Queue("fallback");
fallbackQueue.add("email", {});
fallbackQueue.add("invoice", {});
new Worker("fallback", (job) => {
  if (job.name === "email") return;
  else send(job);
});
const defaultQueue = new Queue("default");
defaultQueue.add("email", {});
defaultQueue.add("invoice", {});
new Worker("default", (job) => {
  switch (job.name) {
    default:
    case "email":
      return send(job);
  }
});
const closureQueue = new Queue("closure");
closureQueue.add("email", {});
closureQueue.add("invoice", {});
new Worker("closure", (job) => {
  const forward = () => send(job);
  if (job.name === "email") return;
  later(forward);
});
