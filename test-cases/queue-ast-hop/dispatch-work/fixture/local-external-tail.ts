import { Queue, Worker } from "bullmq";
import process0 from "./local-external-tail-empty";
import process1 from "./local-external-tail-payload";
import process2 from "./local-external-tail-alias";
import process3 from "./local-external-tail-log";
import process4 from "./local-external-tail-throw";
import process5 from "./local-external-tail-stop";
import process6 from "./local-external-tail-object";
import process7 from "./local-external-tail-field";
import process8 from "./local-external-tail-before";
import process9 from "./local-external-tail-prepare";
import process10 from "./local-external-tail-conditional";
import process11 from "./local-external-tail-test";
import process12 from "./local-external-tail-direct";
import process13 from "./local-external-tail-computed";

const queue0 = new Queue("local-external-tail-empty");
queue0.add("send", {});
queue0.add("invoice-empty", {});
new Worker("local-external-tail-empty", process0);

const queue1 = new Queue("local-external-tail-payload");
queue1.add("send", {});
queue1.add("invoice-payload", {});
new Worker("local-external-tail-payload", process1);

const queue2 = new Queue("local-external-tail-alias");
queue2.add("send", {});
queue2.add("invoice-alias", {});
new Worker("local-external-tail-alias", process2);

const queue3 = new Queue("local-external-tail-log");
queue3.add("send", {});
queue3.add("invoice-log", {});
new Worker("local-external-tail-log", process3);

const queue4 = new Queue("local-external-tail-throw");
queue4.add("send", {});
queue4.add("invoice-throw", {});
new Worker("local-external-tail-throw", process4);

const queue5 = new Queue("local-external-tail-stop");
queue5.add("send", {});
queue5.add("invoice-stop", {});
new Worker("local-external-tail-stop", process5);

const queue6 = new Queue("local-external-tail-object");
queue6.add("send", {});
queue6.add("invoice-object", {});
new Worker("local-external-tail-object", process6);

const queue7 = new Queue("local-external-tail-field");
queue7.add("send", {});
queue7.add("invoice-field", {});
new Worker("local-external-tail-field", process7);

const queue8 = new Queue("local-external-tail-before");
queue8.add("send", {});
queue8.add("invoice-before", {});
new Worker("local-external-tail-before", process8);

const queue9 = new Queue("local-external-tail-prepare");
queue9.add("send", {});
queue9.add("invoice-prepare", {});
new Worker("local-external-tail-prepare", process9);

const queue10 = new Queue("local-external-tail-conditional");
queue10.add("send", {});
queue10.add("invoice-conditional", {});
new Worker("local-external-tail-conditional", process10);

const queue11 = new Queue("local-external-tail-test");
queue11.add("send", {});
queue11.add("invoice-test", {});
new Worker("local-external-tail-test", process11);

const queue12 = new Queue("local-external-tail-direct");
queue12.add("send", {});
queue12.add("invoice-direct", {});
new Worker("local-external-tail-direct", process12);

const queue13 = new Queue("local-external-tail-computed");
queue13.add("send", {});
queue13.add("invoice-computed", {});
new Worker("local-external-tail-computed", process13);
