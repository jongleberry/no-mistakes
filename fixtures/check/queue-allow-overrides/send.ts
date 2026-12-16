import { jobs } from "./queue";

declare const overrides: Record<string, unknown>;
await jobs.add("send", {}, {
  removeOnComplete: true,
  removeOnFail: { count: 100, ...overrides },
});
