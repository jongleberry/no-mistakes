import { Queue } from "glide-mq";

const queue = new Queue("starMixed");
export const enqueueStarMixed = () => queue.add("j", {});
