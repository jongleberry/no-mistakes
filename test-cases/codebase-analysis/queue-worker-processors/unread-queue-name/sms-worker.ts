import { Worker } from "bullmq";
import * as processors from "./sms/processors";

new Worker("sms", async (job) => processors[job.name]());
