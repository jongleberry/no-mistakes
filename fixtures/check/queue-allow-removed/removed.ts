import { jobs } from "./queue";

const overrides: { count?: number | undefined } = { count: 100 };
overrides.count = undefined;
await jobs.add("removed", {}, {
  removeOnComplete: true,
  removeOnFail: { ...overrides },
});
