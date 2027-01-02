import Redis from "ioredis";
import { Queue } from "glide-mq";

export const cache = new Redis();
export const queue = new Queue("events");
