import { Queue, Worker } from "bullmq";
const SEND = "send";

const queue0 = new Queue("local-pattern-else-empty");
queue0.add("send", {});
queue0.add("invoice-empty", {});
new Worker("local-pattern-else-empty", async ({ name, data }) => {
  if (name === SEND) return handle(data);
  else return refreshCache();
});

const queue1 = new Queue("local-pattern-else-payload");
queue1.add("send", {});
queue1.add("invoice-payload", {});
new Worker("local-pattern-else-payload", async ({ name, data }) => {
  if (name === SEND) return handle(data);
  else return save(data);
});

const queue2 = new Queue("local-pattern-else-alias");
queue2.add("send", {});
queue2.add("invoice-alias", {});
new Worker("local-pattern-else-alias", async ({ name, data }) => {
  const input = data;
  if (name === SEND) return handle(data);
  else return save(input);
});

const queue3 = new Queue("local-pattern-else-log");
queue3.add("send", {});
queue3.add("invoice-log", {});
new Worker("local-pattern-else-log", async ({ name, data }) => {
  if (name === SEND) return handle(data);
  else console.log(name);
});

const queue4 = new Queue("local-pattern-else-throw");
queue4.add("send", {});
queue4.add("invoice-throw", {});
new Worker("local-pattern-else-throw", async ({ name, data }) => {
  if (name === SEND) return handle(data);
  else throw new Error("unknown " + name);
});

const queue5 = new Queue("local-pattern-else-stop");
queue5.add("send", {});
queue5.add("invoice-stop", {});
new Worker("local-pattern-else-stop", async ({ name, data }) => {
  if (name === SEND) return handle(data);
  else return;
});
