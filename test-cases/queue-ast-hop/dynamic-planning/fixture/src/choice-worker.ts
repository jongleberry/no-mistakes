import { Worker } from "bullmq";
import { run as known } from "./choice-known";
import { run as unknown } from "./choice-unknown";
new Worker("mail", process.env.MODE ? known : unknown);
