import { Queue, Worker } from "bullmq";
import process0 from "./local-external-else-empty";
import process1 from "./local-external-else-payload";
import process2 from "./local-external-else-alias";
import process3 from "./local-external-else-log";
import process4 from "./local-external-else-throw";
import process5 from "./local-external-else-stop";
import process6 from "./local-external-else-object";
import process7 from "./local-external-else-field";

const queue0 = new Queue("local-external-else-empty");
queue0.add("send", {});
queue0.add("invoice-empty", {});
new Worker("local-external-else-empty", process0);

const queue1 = new Queue("local-external-else-payload");
queue1.add("send", {});
queue1.add("invoice-payload", {});
new Worker("local-external-else-payload", process1);

const queue2 = new Queue("local-external-else-alias");
queue2.add("send", {});
queue2.add("invoice-alias", {});
new Worker("local-external-else-alias", process2);

const queue3 = new Queue("local-external-else-log");
queue3.add("send", {});
queue3.add("invoice-log", {});
new Worker("local-external-else-log", process3);

const queue4 = new Queue("local-external-else-throw");
queue4.add("send", {});
queue4.add("invoice-throw", {});
new Worker("local-external-else-throw", process4);

const queue5 = new Queue("local-external-else-stop");
queue5.add("send", {});
queue5.add("invoice-stop", {});
new Worker("local-external-else-stop", process5);

const queue6 = new Queue("local-external-else-object");
queue6.add("send", {});
queue6.add("invoice-object", {});
new Worker("local-external-else-object", process6);

const queue7 = new Queue("local-external-else-field");
queue7.add("send", {});
queue7.add("invoice-field", {});
new Worker("local-external-else-field", process7);
