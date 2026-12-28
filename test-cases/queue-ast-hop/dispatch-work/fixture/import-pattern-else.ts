import { Queue, Worker } from "bullmq";
import { SEND } from "./names";

const queue0 = new Queue("import-pattern-else-empty");
queue0.add("send", {});
queue0.add("invoice-empty", {});
new Worker("import-pattern-else-empty", async ({ name, data }) => {
  if (name === SEND) return handle(data);
  else return refreshCache();
});

const queue1 = new Queue("import-pattern-else-payload");
queue1.add("send", {});
queue1.add("invoice-payload", {});
new Worker("import-pattern-else-payload", async ({ name, data }) => {
  if (name === SEND) return handle(data);
  else return save(data);
});

const queue2 = new Queue("import-pattern-else-alias");
queue2.add("send", {});
queue2.add("invoice-alias", {});
new Worker("import-pattern-else-alias", async ({ name, data }) => {
  const input = data;
  if (name === SEND) return handle(data);
  else return save(input);
});

const queue3 = new Queue("import-pattern-else-log");
queue3.add("send", {});
queue3.add("invoice-log", {});
new Worker("import-pattern-else-log", async ({ name, data }) => {
  if (name === SEND) return handle(data);
  else console.log(name);
});

const queue4 = new Queue("import-pattern-else-throw");
queue4.add("send", {});
queue4.add("invoice-throw", {});
new Worker("import-pattern-else-throw", async ({ name, data }) => {
  if (name === SEND) return handle(data);
  else throw new Error("unknown " + name);
});

const queue5 = new Queue("import-pattern-else-stop");
queue5.add("send", {});
queue5.add("invoice-stop", {});
new Worker("import-pattern-else-stop", async ({ name, data }) => {
  if (name === SEND) return handle(data);
  else return;
});
