import { mergeConfig } from "vitest/config";

const isCI = Boolean(process.env.CI);

const flaky = isCI ? { test: { retry: 3 } } : {};

export default mergeConfig(flaky, !isCI ? {} : { test: { retry: 0 } });
