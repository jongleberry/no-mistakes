import { Queue, Worker } from "glide-mq";

const queue = new Queue("events");
export const eventsWorker = new Worker("events", async () => {});

export async function enqueueGetterCases() {
  const later = { mode: "debounce", ttl: 1000 };
  await queue.add("getter-mutates-later", {}, {
    deduplication: {
      id: "mutates-later",
      ...{ get touch() { later.mode = "throttle"; return 0; } },
      ...later,
    },
  });
  await queue.add("getter-then-literals", {}, {
    deduplication: {
      id: "then-literals",
      ...{ get touch() { later.mode = "throttle"; return 0; } },
      mode: "debounce",
      ttl: 1000,
    },
  });
  await queue.add("getter-replaced-by-spread", {}, {
    deduplication: {
      id: "replaced-by-spread",
      ...{
        mode: "debounce",
        get ttl() { return 500; },
        ...{ ttl: 1000 },
      },
    },
  });
  await queue.add("effective-getter-control", {}, {
    deduplication: {
      id: "effective-getter",
      ...{
        mode: "debounce",
        get ttl() { return 500; },
        ...{ other: 1 },
      },
    },
  });
}
