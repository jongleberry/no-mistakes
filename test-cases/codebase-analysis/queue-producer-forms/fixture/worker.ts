import { Worker } from "bullmq";
import * as processors from "./processors";

new Worker("emails", async (job) => processors[job.name]());
