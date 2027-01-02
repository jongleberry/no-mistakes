import { Broadcast, Queue } from "glide-mq";

export const sharedQueue = new Queue("shared");
export const sharedBroadcast = new Broadcast("shared");
