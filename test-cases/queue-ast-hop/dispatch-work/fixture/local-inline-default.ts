import { Queue, Worker } from "bullmq";
const SEND = "send";

const queue0 = new Queue("local-inline-default-empty");
queue0.add("send", {});
queue0.add("invoice-empty", {});
new Worker("local-inline-default-empty", async (job) => {
  switch (job.name) {
    case SEND:
      return handle(job.data);
    default:
      return refreshCache();
  }
});

const queue1 = new Queue("local-inline-default-payload");
queue1.add("send", {});
queue1.add("invoice-payload", {});
new Worker("local-inline-default-payload", async (job) => {
  switch (job.name) {
    case SEND:
      return handle(job.data);
    default:
      return save(job.data);
  }
});

const queue2 = new Queue("local-inline-default-alias");
queue2.add("send", {});
queue2.add("invoice-alias", {});
new Worker("local-inline-default-alias", async (job) => {
  const input = job.data;
  switch (job.name) {
    case SEND:
      return handle(job.data);
    default:
      return save(input);
  }
});

const queue3 = new Queue("local-inline-default-log");
queue3.add("send", {});
queue3.add("invoice-log", {});
new Worker("local-inline-default-log", async (job) => {
  switch (job.name) {
    case SEND:
      return handle(job.data);
    default:
      console.log(job.name);
  }
});

const queue4 = new Queue("local-inline-default-throw");
queue4.add("send", {});
queue4.add("invoice-throw", {});
new Worker("local-inline-default-throw", async (job) => {
  switch (job.name) {
    case SEND:
      return handle(job.data);
    default:
      throw new Error("unknown " + job.name);
  }
});

const queue5 = new Queue("local-inline-default-stop");
queue5.add("send", {});
queue5.add("invoice-stop", {});
new Worker("local-inline-default-stop", async (job) => {
  switch (job.name) {
    case SEND:
      return handle(job.data);
    default:
      return;
  }
});

const queue6 = new Queue("local-inline-default-object");
queue6.add("send", {});
queue6.add("invoice-object", {});
new Worker("local-inline-default-object", async (job) => {
  const { data } = job;
  switch (job.name) {
    case SEND:
      return handle(job.data);
    default:
      return save(data);
  }
});

const queue7 = new Queue("local-inline-default-field");
queue7.add("send", {});
queue7.add("invoice-field", {});
new Worker("local-inline-default-field", async (job) => {
  const { id } = job.data;
  switch (job.name) {
    case SEND:
      return handle(job.data);
    default:
      return save(id);
  }
});
