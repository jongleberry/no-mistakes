import { Queue, Worker } from "bullmq";
const SEND = "send";

const queue0 = new Queue("local-pattern-default-empty");
queue0.add("send", {});
queue0.add("invoice-empty", {});
new Worker("local-pattern-default-empty", async ({ name, data }) => {
  switch (name) {
    case SEND:
      return handle(data);
    default:
      return refreshCache();
  }
});

const queue1 = new Queue("local-pattern-default-payload");
queue1.add("send", {});
queue1.add("invoice-payload", {});
new Worker("local-pattern-default-payload", async ({ name, data }) => {
  switch (name) {
    case SEND:
      return handle(data);
    default:
      return save(data);
  }
});

const queue2 = new Queue("local-pattern-default-alias");
queue2.add("send", {});
queue2.add("invoice-alias", {});
new Worker("local-pattern-default-alias", async ({ name, data }) => {
  const input = data;
  switch (name) {
    case SEND:
      return handle(data);
    default:
      return save(input);
  }
});

const queue3 = new Queue("local-pattern-default-log");
queue3.add("send", {});
queue3.add("invoice-log", {});
new Worker("local-pattern-default-log", async ({ name, data }) => {
  switch (name) {
    case SEND:
      return handle(data);
    default:
      console.log(name);
  }
});

const queue4 = new Queue("local-pattern-default-throw");
queue4.add("send", {});
queue4.add("invoice-throw", {});
new Worker("local-pattern-default-throw", async ({ name, data }) => {
  switch (name) {
    case SEND:
      return handle(data);
    default:
      throw new Error("unknown " + name);
  }
});

const queue5 = new Queue("local-pattern-default-stop");
queue5.add("send", {});
queue5.add("invoice-stop", {});
new Worker("local-pattern-default-stop", async ({ name, data }) => {
  switch (name) {
    case SEND:
      return handle(data);
    default:
      return;
  }
});
