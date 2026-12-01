import { Queue, Worker } from "glide-mq";

const queue = new Queue("events");

export async function enqueueWithDynamicDebounce() {
  await queue.add("event", {}, {
    deduplication: {
      id: "event",
      ...{
        get ttl() {
          this.mode = "throttle";
          return 500;
        },
        mode: "debounce",
      },
      ttl: 1000,
    },
  });
}

export const eventsWorker = new Worker("events", async () => {});
