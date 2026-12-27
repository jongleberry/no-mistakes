import { Queue, Worker } from "bullmq";
const SEND = "send";

const queue0 = new Queue("local-inline-tail-empty");
queue0.add("send", {});
queue0.add("invoice-empty", {});
new Worker("local-inline-tail-empty", async (job) => {
  if (job.name === SEND) return handle(job.data);
  return refreshCache();
});

const queue1 = new Queue("local-inline-tail-payload");
queue1.add("send", {});
queue1.add("invoice-payload", {});
new Worker("local-inline-tail-payload", async (job) => {
  if (job.name === SEND) return handle(job.data);
  return save(job.data);
});

const queue2 = new Queue("local-inline-tail-alias");
queue2.add("send", {});
queue2.add("invoice-alias", {});
new Worker("local-inline-tail-alias", async (job) => {
  const input = job.data;
  if (job.name === SEND) return handle(job.data);
  return save(input);
});

const queue3 = new Queue("local-inline-tail-log");
queue3.add("send", {});
queue3.add("invoice-log", {});
new Worker("local-inline-tail-log", async (job) => {
  if (job.name === SEND) return handle(job.data);
  console.log(job.name);
});

const queue4 = new Queue("local-inline-tail-throw");
queue4.add("send", {});
queue4.add("invoice-throw", {});
new Worker("local-inline-tail-throw", async (job) => {
  if (job.name === SEND) return handle(job.data);
  throw new Error("unknown " + job.name);
});

const queue5 = new Queue("local-inline-tail-stop");
queue5.add("send", {});
queue5.add("invoice-stop", {});
new Worker("local-inline-tail-stop", async (job) => {
  if (job.name === SEND) return handle(job.data);
  return;
});

const queue6 = new Queue("local-inline-tail-object");
queue6.add("send", {});
queue6.add("invoice-object", {});
new Worker("local-inline-tail-object", async (job) => {
  const { data } = job;
  if (job.name === SEND) return handle(job.data);
  return save(data);
});

const queue7 = new Queue("local-inline-tail-field");
queue7.add("send", {});
queue7.add("invoice-field", {});
new Worker("local-inline-tail-field", async (job) => {
  const { id } = job.data;
  if (job.name === SEND) return handle(job.data);
  return save(id);
});

const queue8 = new Queue("local-inline-tail-before");
queue8.add("send", {});
queue8.add("invoice-before", {});
new Worker("local-inline-tail-before", async (job) => {
  const saved = await save(job.data);
  if (job.name === SEND) return;
});

const queue9 = new Queue("local-inline-tail-prepare");
queue9.add("send", {});
queue9.add("invoice-prepare", {});
new Worker("local-inline-tail-prepare", async (job) => {
  const data = job.data;
  if (job.name === SEND) return handle(job.data);
});

const queue10 = new Queue("local-inline-tail-conditional");
queue10.add("send", {});
queue10.add("invoice-conditional", {});
new Worker("local-inline-tail-conditional", async (job) => {
  if (job.name === SEND) return handle(job.data);
  const result = enabled && save(job.data);
});

const queue11 = new Queue("local-inline-tail-test");
queue11.add("send", {});
queue11.add("invoice-test", {});
new Worker("local-inline-tail-test", async (job) => {
  if (job.name === SEND) return handle(job.data);
  if (job.data.dryRun) return;
});

const queue12 = new Queue("local-inline-tail-direct");
queue12.add("send", {});
queue12.add("invoice-direct", {});
new Worker("local-inline-tail-direct", async (job) => {
  const input = job.data;
  if (job.name === SEND) return handle(job.data);
  return input;
});

const queue13 = new Queue("local-inline-tail-computed");
queue13.add("send", {});
queue13.add("invoice-computed", {});
new Worker("local-inline-tail-computed", async (job) => {
  const { id } = job.data;
  if (job.name === SEND) return handle(job.data);
  return id;
});
