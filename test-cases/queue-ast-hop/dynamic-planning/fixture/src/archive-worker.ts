import { Worker } from "bullmq";
import { run } from "./archive-processor";
new Worker("mail", run);
