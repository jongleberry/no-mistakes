import { Worker } from "bullmq";
import * as emailProcessors from "./email/processors";
import * as smsProcessors from "./sms/processors";
import { createLogger } from "./logger";
import { withTracing } from "./tracing";

const logger = createLogger();
const handleSms = async (job) => smsProcessors[job.name](job, logger);

new Worker("emails", async (job) => emailProcessors[job.name](job, logger));
new Worker("sms", withTracing(handleSms));
