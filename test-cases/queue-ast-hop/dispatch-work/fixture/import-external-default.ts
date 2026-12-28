import { Queue, Worker } from "bullmq";
import process0 from "./import-external-default-empty";
import process1 from "./import-external-default-payload";
import process2 from "./import-external-default-alias";
import process3 from "./import-external-default-log";
import process4 from "./import-external-default-throw";
import process5 from "./import-external-default-stop";
import process6 from "./import-external-default-object";
import process7 from "./import-external-default-field";

const queue0 = new Queue("import-external-default-empty");
queue0.add("send", {});
queue0.add("invoice-empty", {});
new Worker("import-external-default-empty", process0);

const queue1 = new Queue("import-external-default-payload");
queue1.add("send", {});
queue1.add("invoice-payload", {});
new Worker("import-external-default-payload", process1);

const queue2 = new Queue("import-external-default-alias");
queue2.add("send", {});
queue2.add("invoice-alias", {});
new Worker("import-external-default-alias", process2);

const queue3 = new Queue("import-external-default-log");
queue3.add("send", {});
queue3.add("invoice-log", {});
new Worker("import-external-default-log", process3);

const queue4 = new Queue("import-external-default-throw");
queue4.add("send", {});
queue4.add("invoice-throw", {});
new Worker("import-external-default-throw", process4);

const queue5 = new Queue("import-external-default-stop");
queue5.add("send", {});
queue5.add("invoice-stop", {});
new Worker("import-external-default-stop", process5);

const queue6 = new Queue("import-external-default-object");
queue6.add("send", {});
queue6.add("invoice-object", {});
new Worker("import-external-default-object", process6);

const queue7 = new Queue("import-external-default-field");
queue7.add("send", {});
queue7.add("invoice-field", {});
new Worker("import-external-default-field", process7);
