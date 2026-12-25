import { Worker } from "bullmq";
import * as processors from "./email/processors";

new Worker("emails", async (job) => processors[job.name]());
