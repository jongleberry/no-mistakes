import { jobs } from "./queue";

await jobs.add("send", {}, { removeOnComplete: true, removeOnFail: 100 });

declare const overrides: Record<string, unknown>;
const age = 300;
const keep = { age };
await jobs.add("later", {}, {
  removeOnComplete: { ...overrides, count: 100 },
  removeOnFail: { ...keep, count: undefined },
});
