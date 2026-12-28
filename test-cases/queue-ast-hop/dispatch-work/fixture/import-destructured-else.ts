import { Queue, Worker } from "bullmq";
import process0 from "./import-destructured-else-empty";
import process1 from "./import-destructured-else-payload";
import process2 from "./import-destructured-else-alias";
import process3 from "./import-destructured-else-log";
import process4 from "./import-destructured-else-throw";
import process5 from "./import-destructured-else-stop";

const queue0 = new Queue("import-destructured-else-empty");
queue0.add("send", {});
queue0.add("invoice-empty", {});
new Worker("import-destructured-else-empty", process0);

const queue1 = new Queue("import-destructured-else-payload");
queue1.add("send", {});
queue1.add("invoice-payload", {});
new Worker("import-destructured-else-payload", process1);

const queue2 = new Queue("import-destructured-else-alias");
queue2.add("send", {});
queue2.add("invoice-alias", {});
new Worker("import-destructured-else-alias", process2);

const queue3 = new Queue("import-destructured-else-log");
queue3.add("send", {});
queue3.add("invoice-log", {});
new Worker("import-destructured-else-log", process3);

const queue4 = new Queue("import-destructured-else-throw");
queue4.add("send", {});
queue4.add("invoice-throw", {});
new Worker("import-destructured-else-throw", process4);

const queue5 = new Queue("import-destructured-else-stop");
queue5.add("send", {});
queue5.add("invoice-stop", {});
new Worker("import-destructured-else-stop", process5);
