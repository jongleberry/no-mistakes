import { Worker, BroadcastWorker } from "./barrel";
import { a } from "./a";
import { b } from "./b";
new Worker("jobs", flag ? a : b);
new BroadcastWorker("events", flag
  ? async job => { if (job.name === "named") return true; }
  : async job => job.data);
const named = async job => { if (job.name === "named") return true; };
const all = async job => job.data;
new BroadcastWorker("local", flag ? named : all);
