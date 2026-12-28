import { Queue, Worker } from "bullmq";
import process0 from "./local-external-default-empty";
import process1 from "./local-external-default-payload";
import process2 from "./local-external-default-alias";
import process3 from "./local-external-default-log";
import process4 from "./local-external-default-throw";
import process5 from "./local-external-default-stop";
import process6 from "./local-external-default-object";
import process7 from "./local-external-default-field";

const queue0 = new Queue("local-external-default-empty");
queue0.add("send", {});
queue0.add("invoice-empty", {});
new Worker("local-external-default-empty", process0);

const queue1 = new Queue("local-external-default-payload");
queue1.add("send", {});
queue1.add("invoice-payload", {});
new Worker("local-external-default-payload", process1);

const queue2 = new Queue("local-external-default-alias");
queue2.add("send", {});
queue2.add("invoice-alias", {});
new Worker("local-external-default-alias", process2);

const queue3 = new Queue("local-external-default-log");
queue3.add("send", {});
queue3.add("invoice-log", {});
new Worker("local-external-default-log", process3);

const queue4 = new Queue("local-external-default-throw");
queue4.add("send", {});
queue4.add("invoice-throw", {});
new Worker("local-external-default-throw", process4);

const queue5 = new Queue("local-external-default-stop");
queue5.add("send", {});
queue5.add("invoice-stop", {});
new Worker("local-external-default-stop", process5);

const queue6 = new Queue("local-external-default-object");
queue6.add("send", {});
queue6.add("invoice-object", {});
new Worker("local-external-default-object", process6);

const queue7 = new Queue("local-external-default-field");
queue7.add("send", {});
queue7.add("invoice-field", {});
new Worker("local-external-default-field", process7);
