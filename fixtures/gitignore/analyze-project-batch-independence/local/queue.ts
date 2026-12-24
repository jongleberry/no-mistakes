import { Queue } from "bullmq";

export const scratch = new Queue("scratch");
export const enqueueScratch = () => scratch.add("scratch-job", {});
