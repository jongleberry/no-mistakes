import { Queue } from "glide-mq";

const queue = new Queue("missingLocal");
export const enqueueMissingLocal = () => queue.add("j", {});
