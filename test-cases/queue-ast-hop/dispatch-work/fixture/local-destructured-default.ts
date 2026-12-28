import { Queue, Worker } from "bullmq";
import process0 from "./local-destructured-default-empty";
import process1 from "./local-destructured-default-payload";
import process2 from "./local-destructured-default-alias";
import process3 from "./local-destructured-default-log";
import process4 from "./local-destructured-default-throw";
import process5 from "./local-destructured-default-stop";

const queue0 = new Queue("local-destructured-default-empty");
queue0.add("send", {});
queue0.add("invoice-empty", {});
new Worker("local-destructured-default-empty", process0);

const queue1 = new Queue("local-destructured-default-payload");
queue1.add("send", {});
queue1.add("invoice-payload", {});
new Worker("local-destructured-default-payload", process1);

const queue2 = new Queue("local-destructured-default-alias");
queue2.add("send", {});
queue2.add("invoice-alias", {});
new Worker("local-destructured-default-alias", process2);

const queue3 = new Queue("local-destructured-default-log");
queue3.add("send", {});
queue3.add("invoice-log", {});
new Worker("local-destructured-default-log", process3);

const queue4 = new Queue("local-destructured-default-throw");
queue4.add("send", {});
queue4.add("invoice-throw", {});
new Worker("local-destructured-default-throw", process4);

const queue5 = new Queue("local-destructured-default-stop");
queue5.add("send", {});
queue5.add("invoice-stop", {});
new Worker("local-destructured-default-stop", process5);
