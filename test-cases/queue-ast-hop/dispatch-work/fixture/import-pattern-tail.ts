import { Queue, Worker } from "bullmq";
import { SEND } from "./names";

const queue0 = new Queue("import-pattern-tail-empty");
queue0.add("send", {});
queue0.add("invoice-empty", {});
new Worker("import-pattern-tail-empty", async ({ name, data }) => {
  if (name === SEND) return handle(data);
  return refreshCache();
});

const queue1 = new Queue("import-pattern-tail-payload");
queue1.add("send", {});
queue1.add("invoice-payload", {});
new Worker("import-pattern-tail-payload", async ({ name, data }) => {
  if (name === SEND) return handle(data);
  return save(data);
});

const queue2 = new Queue("import-pattern-tail-alias");
queue2.add("send", {});
queue2.add("invoice-alias", {});
new Worker("import-pattern-tail-alias", async ({ name, data }) => {
  const input = data;
  if (name === SEND) return handle(data);
  return save(input);
});

const queue3 = new Queue("import-pattern-tail-log");
queue3.add("send", {});
queue3.add("invoice-log", {});
new Worker("import-pattern-tail-log", async ({ name, data }) => {
  if (name === SEND) return handle(data);
  console.log(name);
});

const queue4 = new Queue("import-pattern-tail-throw");
queue4.add("send", {});
queue4.add("invoice-throw", {});
new Worker("import-pattern-tail-throw", async ({ name, data }) => {
  if (name === SEND) return handle(data);
  throw new Error("unknown " + name);
});

const queue5 = new Queue("import-pattern-tail-stop");
queue5.add("send", {});
queue5.add("invoice-stop", {});
new Worker("import-pattern-tail-stop", async ({ name, data }) => {
  if (name === SEND) return handle(data);
  return;
});

const queue6 = new Queue("import-pattern-tail-bound");
queue6.add("send", {});
queue6.add("invoice-bound", {});
new Worker("import-pattern-tail-bound", async ({ name, data }) => {
  if (name === SEND) return handle(data);
  return data;
});

const queue7 = new Queue("import-pattern-tail-opaque");
queue7.add("send", {});
queue7.add("invoice-opaque", {});
new Worker("import-pattern-tail-opaque", async ({ name, data }) => {
  if (name === SEND) return handle(data);
  return outcome;
});
