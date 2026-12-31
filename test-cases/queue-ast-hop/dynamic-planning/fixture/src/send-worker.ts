import { Worker } from "bullmq";
import { run } from "./send-processor";
new Worker("mail", run);
