import { Worker } from "bullmq";
import * as emailProcessors from "./email/processors";
import * as smsProcessors from "./sms/processors";

new Worker("emails", async (job) => emailProcessors[job.name]());
new Worker("sms", async (job) => smsProcessors[job.name]());
