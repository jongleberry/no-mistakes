import { Metrics } from "@example/metrics";
import Redis from "ioredis";

const redis = new Redis("redis://example.invalid");
const metrics = new Metrics();

export async function publishCache(id: string) {
  return redis.set("order:" + id, "1");
}

export async function flushMetrics(id: string) {
  return metrics.flush(id);
}
