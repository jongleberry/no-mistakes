import { Worker } from "bullmq";
import * as email from "./email/processors";
import * as sms from "./sms/processors";

const registry = { jobs: { ...email } };
Object.assign(registry.jobs, sms);

new Worker("messages", async (job) => registry.jobs[job.name]());
new Worker("emails", async (job) => email[job.name]());
