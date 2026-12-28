import { Queue, Worker } from "bullmq";
import process0 from "./import-external-tail-empty";
import process1 from "./import-external-tail-payload";
import process2 from "./import-external-tail-alias";
import process3 from "./import-external-tail-log";
import process4 from "./import-external-tail-throw";
import process5 from "./import-external-tail-stop";
import process6 from "./import-external-tail-object";
import process7 from "./import-external-tail-field";
import process8 from "./import-external-tail-before";
import process9 from "./import-external-tail-prepare";
import process10 from "./import-external-tail-conditional";
import process11 from "./import-external-tail-test";
import process12 from "./import-external-tail-direct";
import process13 from "./import-external-tail-computed";

const queue0 = new Queue("import-external-tail-empty");
queue0.add("send", {});
queue0.add("invoice-empty", {});
new Worker("import-external-tail-empty", process0);

const queue1 = new Queue("import-external-tail-payload");
queue1.add("send", {});
queue1.add("invoice-payload", {});
new Worker("import-external-tail-payload", process1);

const queue2 = new Queue("import-external-tail-alias");
queue2.add("send", {});
queue2.add("invoice-alias", {});
new Worker("import-external-tail-alias", process2);

const queue3 = new Queue("import-external-tail-log");
queue3.add("send", {});
queue3.add("invoice-log", {});
new Worker("import-external-tail-log", process3);

const queue4 = new Queue("import-external-tail-throw");
queue4.add("send", {});
queue4.add("invoice-throw", {});
new Worker("import-external-tail-throw", process4);

const queue5 = new Queue("import-external-tail-stop");
queue5.add("send", {});
queue5.add("invoice-stop", {});
new Worker("import-external-tail-stop", process5);

const queue6 = new Queue("import-external-tail-object");
queue6.add("send", {});
queue6.add("invoice-object", {});
new Worker("import-external-tail-object", process6);

const queue7 = new Queue("import-external-tail-field");
queue7.add("send", {});
queue7.add("invoice-field", {});
new Worker("import-external-tail-field", process7);

const queue8 = new Queue("import-external-tail-before");
queue8.add("send", {});
queue8.add("invoice-before", {});
new Worker("import-external-tail-before", process8);

const queue9 = new Queue("import-external-tail-prepare");
queue9.add("send", {});
queue9.add("invoice-prepare", {});
new Worker("import-external-tail-prepare", process9);

const queue10 = new Queue("import-external-tail-conditional");
queue10.add("send", {});
queue10.add("invoice-conditional", {});
new Worker("import-external-tail-conditional", process10);

const queue11 = new Queue("import-external-tail-test");
queue11.add("send", {});
queue11.add("invoice-test", {});
new Worker("import-external-tail-test", process11);

const queue12 = new Queue("import-external-tail-direct");
queue12.add("send", {});
queue12.add("invoice-direct", {});
new Worker("import-external-tail-direct", process12);

const queue13 = new Queue("import-external-tail-computed");
queue13.add("send", {});
queue13.add("invoice-computed", {});
new Worker("import-external-tail-computed", process13);
