import { Worker } from "bullmq";
import { run } from "./dynamic-processor";
new Worker("mail", run);
