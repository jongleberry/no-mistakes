import { Queue, Worker } from "bullmq";
import process0 from "./import-destructured-tail-empty";
import process1 from "./import-destructured-tail-payload";
import process2 from "./import-destructured-tail-alias";
import process3 from "./import-destructured-tail-log";
import process4 from "./import-destructured-tail-throw";
import process5 from "./import-destructured-tail-stop";
import process6 from "./import-destructured-tail-bound";
import process7 from "./import-destructured-tail-opaque";

const queue0 = new Queue("import-destructured-tail-empty");
queue0.add("send", {});
queue0.add("invoice-empty", {});
new Worker("import-destructured-tail-empty", process0);

const queue1 = new Queue("import-destructured-tail-payload");
queue1.add("send", {});
queue1.add("invoice-payload", {});
new Worker("import-destructured-tail-payload", process1);

const queue2 = new Queue("import-destructured-tail-alias");
queue2.add("send", {});
queue2.add("invoice-alias", {});
new Worker("import-destructured-tail-alias", process2);

const queue3 = new Queue("import-destructured-tail-log");
queue3.add("send", {});
queue3.add("invoice-log", {});
new Worker("import-destructured-tail-log", process3);

const queue4 = new Queue("import-destructured-tail-throw");
queue4.add("send", {});
queue4.add("invoice-throw", {});
new Worker("import-destructured-tail-throw", process4);

const queue5 = new Queue("import-destructured-tail-stop");
queue5.add("send", {});
queue5.add("invoice-stop", {});
new Worker("import-destructured-tail-stop", process5);

const queue6 = new Queue("import-destructured-tail-bound");
queue6.add("send", {});
queue6.add("invoice-bound", {});
new Worker("import-destructured-tail-bound", process6);

const queue7 = new Queue("import-destructured-tail-opaque");
queue7.add("send", {});
queue7.add("invoice-opaque", {});
new Worker("import-destructured-tail-opaque", process7);
