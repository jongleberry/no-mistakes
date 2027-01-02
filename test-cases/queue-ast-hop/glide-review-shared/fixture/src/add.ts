import { Queue } from "glide-mq";

const queue = new Queue("events");
queue.add("billing.paid", {});
