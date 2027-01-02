import { Queue } from "bullmq";
import { b } from "./b.js";
export const a = b.inner;
export const jobs = new Queue("jobs");
