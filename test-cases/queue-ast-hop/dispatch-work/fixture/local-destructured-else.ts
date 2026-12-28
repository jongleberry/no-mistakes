import { Queue, Worker } from "bullmq";
import process0 from "./local-destructured-else-empty";
import process1 from "./local-destructured-else-payload";
import process2 from "./local-destructured-else-alias";
import process3 from "./local-destructured-else-log";
import process4 from "./local-destructured-else-throw";
import process5 from "./local-destructured-else-stop";

const queue0 = new Queue("local-destructured-else-empty");
queue0.add("send", {});
queue0.add("invoice-empty", {});
new Worker("local-destructured-else-empty", process0);

const queue1 = new Queue("local-destructured-else-payload");
queue1.add("send", {});
queue1.add("invoice-payload", {});
new Worker("local-destructured-else-payload", process1);

const queue2 = new Queue("local-destructured-else-alias");
queue2.add("send", {});
queue2.add("invoice-alias", {});
new Worker("local-destructured-else-alias", process2);

const queue3 = new Queue("local-destructured-else-log");
queue3.add("send", {});
queue3.add("invoice-log", {});
new Worker("local-destructured-else-log", process3);

const queue4 = new Queue("local-destructured-else-throw");
queue4.add("send", {});
queue4.add("invoice-throw", {});
new Worker("local-destructured-else-throw", process4);

const queue5 = new Queue("local-destructured-else-stop");
queue5.add("send", {});
queue5.add("invoice-stop", {});
new Worker("local-destructured-else-stop", process5);
