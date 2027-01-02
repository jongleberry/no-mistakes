import { Queue, Worker } from "glide-mq";
import { J } from "./a";
import { J as Via } from "./barrel";
import { o, mutable, replaced } from "./a";

export const go = () => J.q.add("send", {});
Via.q.add("barrel", {});
o.q.add("write", {});
mutable.q.add("let", {});
replaced.q.add("replaced", {});
new Worker(J.q.name, async () => {});
new Worker(Via.q.name, async () => {});
new Worker(o.q.name, async () => {});
new Worker(mutable.q.name, async () => {});
new Worker(replaced.q.name, async () => {});
