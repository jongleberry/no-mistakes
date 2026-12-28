import { Worker } from "bullmq";
import { alpha, beta } from "./queues";

new Worker("alpha", async () => beta.add("send", {}));
new Worker("beta", async () => alpha.add("start", {}));

export const enqueue = (job: string) => alpha.add(job, {});
