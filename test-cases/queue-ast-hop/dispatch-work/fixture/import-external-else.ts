import { Queue, Worker } from "bullmq";
import process0 from "./import-external-else-empty";
import process1 from "./import-external-else-payload";
import process2 from "./import-external-else-alias";
import process3 from "./import-external-else-log";
import process4 from "./import-external-else-throw";
import process5 from "./import-external-else-stop";
import process6 from "./import-external-else-object";
import process7 from "./import-external-else-field";

const queue0 = new Queue("import-external-else-empty");
queue0.add("send", {});
queue0.add("invoice-empty", {});
new Worker("import-external-else-empty", process0);

const queue1 = new Queue("import-external-else-payload");
queue1.add("send", {});
queue1.add("invoice-payload", {});
new Worker("import-external-else-payload", process1);

const queue2 = new Queue("import-external-else-alias");
queue2.add("send", {});
queue2.add("invoice-alias", {});
new Worker("import-external-else-alias", process2);

const queue3 = new Queue("import-external-else-log");
queue3.add("send", {});
queue3.add("invoice-log", {});
new Worker("import-external-else-log", process3);

const queue4 = new Queue("import-external-else-throw");
queue4.add("send", {});
queue4.add("invoice-throw", {});
new Worker("import-external-else-throw", process4);

const queue5 = new Queue("import-external-else-stop");
queue5.add("send", {});
queue5.add("invoice-stop", {});
new Worker("import-external-else-stop", process5);

const queue6 = new Queue("import-external-else-object");
queue6.add("send", {});
queue6.add("invoice-object", {});
new Worker("import-external-else-object", process6);

const queue7 = new Queue("import-external-else-field");
queue7.add("send", {});
queue7.add("invoice-field", {});
new Worker("import-external-else-field", process7);
