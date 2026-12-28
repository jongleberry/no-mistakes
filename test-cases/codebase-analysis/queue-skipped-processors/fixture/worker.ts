import { Worker } from "bullmq";
import * as email from "./email/processors";
import * as sms from "./sms/processors";

new Worker("emails", async (job) => email[job.name]());
new Worker("sms", async (job) => sms[job.name]());
