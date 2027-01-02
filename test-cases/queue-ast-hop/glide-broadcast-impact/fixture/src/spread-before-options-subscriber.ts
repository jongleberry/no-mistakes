import { BroadcastWorker } from "glide-mq";

declare const arguments_: unknown[];

new BroadcastWorker("events", ...arguments_);
