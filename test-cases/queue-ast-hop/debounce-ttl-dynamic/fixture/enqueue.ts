import { Queue, Worker } from "glide-mq";

const queue = new Queue("events");
new Worker("events", async () => {});

export async function enqueue(mode: "debounce" | "throttle") {
  await queue.add("dynamic", {}, { deduplication: { id: "event", mode, ttl: 1000 } });
  const later = { mode: "debounce", ttl: 1000 };
  await queue.add("getter-mutates-later", {}, {
    deduplication: {
      id: "event",
      ...{ get touch() { later.mode = "throttle"; return 0; } },
      ...later,
    },
  });
  await queue.add("effective-getter-control", {}, {
    deduplication: {
      id: "event",
      ...{
        mode: "debounce",
        get ttl() { return 500; },
        ...{ other: 1 },
      },
    },
  });
}
