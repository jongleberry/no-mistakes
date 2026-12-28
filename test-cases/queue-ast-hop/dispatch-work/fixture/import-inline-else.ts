import { Queue, Worker } from "bullmq";
import { SEND } from "./names";

const queue0 = new Queue("import-inline-else-empty");
queue0.add("send", {});
queue0.add("invoice-empty", {});
new Worker("import-inline-else-empty", async (job) => {
  if (job.name === SEND) return handle(job.data);
  else return refreshCache();
});

const queue1 = new Queue("import-inline-else-payload");
queue1.add("send", {});
queue1.add("invoice-payload", {});
new Worker("import-inline-else-payload", async (job) => {
  if (job.name === SEND) return handle(job.data);
  else return save(job.data);
});

const queue2 = new Queue("import-inline-else-alias");
queue2.add("send", {});
queue2.add("invoice-alias", {});
new Worker("import-inline-else-alias", async (job) => {
  const input = job.data;
  if (job.name === SEND) return handle(job.data);
  else return save(input);
});

const queue3 = new Queue("import-inline-else-log");
queue3.add("send", {});
queue3.add("invoice-log", {});
new Worker("import-inline-else-log", async (job) => {
  if (job.name === SEND) return handle(job.data);
  else console.log(job.name);
});

const queue4 = new Queue("import-inline-else-throw");
queue4.add("send", {});
queue4.add("invoice-throw", {});
new Worker("import-inline-else-throw", async (job) => {
  if (job.name === SEND) return handle(job.data);
  else throw new Error("unknown " + job.name);
});

const queue5 = new Queue("import-inline-else-stop");
queue5.add("send", {});
queue5.add("invoice-stop", {});
new Worker("import-inline-else-stop", async (job) => {
  if (job.name === SEND) return handle(job.data);
  else return;
});

const queue6 = new Queue("import-inline-else-object");
queue6.add("send", {});
queue6.add("invoice-object", {});
new Worker("import-inline-else-object", async (job) => {
  const { data } = job;
  if (job.name === SEND) return handle(job.data);
  else return save(data);
});

const queue7 = new Queue("import-inline-else-field");
queue7.add("send", {});
queue7.add("invoice-field", {});
new Worker("import-inline-else-field", async (job) => {
  const { id } = job.data;
  if (job.name === SEND) return handle(job.data);
  else return save(id);
});
