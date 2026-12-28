import { Queue, Worker } from "bullmq";
import process0 from "./import-destructured-default-empty";
import process1 from "./import-destructured-default-payload";
import process2 from "./import-destructured-default-alias";
import process3 from "./import-destructured-default-log";
import process4 from "./import-destructured-default-throw";
import process5 from "./import-destructured-default-stop";

const queue0 = new Queue("import-destructured-default-empty");
queue0.add("send", {});
queue0.add("invoice-empty", {});
new Worker("import-destructured-default-empty", process0);

const queue1 = new Queue("import-destructured-default-payload");
queue1.add("send", {});
queue1.add("invoice-payload", {});
new Worker("import-destructured-default-payload", process1);

const queue2 = new Queue("import-destructured-default-alias");
queue2.add("send", {});
queue2.add("invoice-alias", {});
new Worker("import-destructured-default-alias", process2);

const queue3 = new Queue("import-destructured-default-log");
queue3.add("send", {});
queue3.add("invoice-log", {});
new Worker("import-destructured-default-log", process3);

const queue4 = new Queue("import-destructured-default-throw");
queue4.add("send", {});
queue4.add("invoice-throw", {});
new Worker("import-destructured-default-throw", process4);

const queue5 = new Queue("import-destructured-default-stop");
queue5.add("send", {});
queue5.add("invoice-stop", {});
new Worker("import-destructured-default-stop", process5);
