import { jobs } from "./queue";

const overrides: { count?: number | undefined } = { count: undefined };
overrides.count = 100;
await jobs.add("bounded", {}, {
  removeOnComplete: true,
  removeOnFail: { count: 500, ...overrides },
});
