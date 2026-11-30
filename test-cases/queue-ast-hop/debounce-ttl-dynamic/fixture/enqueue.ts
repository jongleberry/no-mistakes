import { Queue, Worker } from "glide-mq";

const queue = new Queue("events");
new Worker("events", async () => {});

export async function enqueue(mode: "debounce" | "throttle") {
  await queue.add("dynamic", {}, { deduplication: { id: "event", mode, ttl: 1000 } });
}
