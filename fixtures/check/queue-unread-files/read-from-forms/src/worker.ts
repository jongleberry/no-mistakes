import { Worker } from "bullmq";
import { RETURNS } from "./legacy/worker-name";

export const returns = new Worker(RETURNS, async () => {});
