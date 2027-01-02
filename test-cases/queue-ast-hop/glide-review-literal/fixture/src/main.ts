import Redis from "ioredis";
import { Queue, Worker } from "glide-mq";

const redis = new Redis();
redis.publish("cache:invalidate", id);
const queue = new Queue("events");
queue.publish("cache:invalidate", id);
new Worker("events", async (job) => {
  switch (job.name) {
    case "dead":
      return job.data;
  }
});
