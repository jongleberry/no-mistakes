import { Queue, Worker } from "bullmq";
import { SEND } from "./names";

const queue0 = new Queue("import-pattern-default-empty");
queue0.add("send", {});
queue0.add("invoice-empty", {});
new Worker("import-pattern-default-empty", async ({ name, data }) => {
  switch (name) {
    case SEND:
      return handle(data);
    default:
      return refreshCache();
  }
});

const queue1 = new Queue("import-pattern-default-payload");
queue1.add("send", {});
queue1.add("invoice-payload", {});
new Worker("import-pattern-default-payload", async ({ name, data }) => {
  switch (name) {
    case SEND:
      return handle(data);
    default:
      return save(data);
  }
});

const queue2 = new Queue("import-pattern-default-alias");
queue2.add("send", {});
queue2.add("invoice-alias", {});
new Worker("import-pattern-default-alias", async ({ name, data }) => {
  const input = data;
  switch (name) {
    case SEND:
      return handle(data);
    default:
      return save(input);
  }
});

const queue3 = new Queue("import-pattern-default-log");
queue3.add("send", {});
queue3.add("invoice-log", {});
new Worker("import-pattern-default-log", async ({ name, data }) => {
  switch (name) {
    case SEND:
      return handle(data);
    default:
      console.log(name);
  }
});

const queue4 = new Queue("import-pattern-default-throw");
queue4.add("send", {});
queue4.add("invoice-throw", {});
new Worker("import-pattern-default-throw", async ({ name, data }) => {
  switch (name) {
    case SEND:
      return handle(data);
    default:
      throw new Error("unknown " + name);
  }
});

const queue5 = new Queue("import-pattern-default-stop");
queue5.add("send", {});
queue5.add("invoice-stop", {});
new Worker("import-pattern-default-stop", async ({ name, data }) => {
  switch (name) {
    case SEND:
      return handle(data);
    default:
      return;
  }
});
