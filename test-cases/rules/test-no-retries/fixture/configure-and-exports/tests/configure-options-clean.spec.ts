import { test } from "@playwright/test";
import { remoteOptions } from "../src/configure-options";

const cleanOpts = { retries: 0, mode: "parallel" as const };
const zero = 0;
const parallel = "parallel" as const;
const serialOpts = { mode: "serial" as const };

test.describe.configure(cleanOpts);
test.describe.configure({ retries: zero, mode: parallel });
test.describe.configure({ ...remoteOptions, retries: 0 });
test.describe.configure({ ...serialOpts, mode: "parallel" });
test.describe.configure();
test.describe.configure(undefined);

const ci = Boolean(process.env.CI);
const ciRetries = ci ? 1 : 0;
test.describe.configure(ci ? { retries: 0 } : { retries: ciRetries });

const unaryRetries = +(ci ? 1 : 0);
const numberRetries = Number(ci ? 1 : 0);
test.describe.configure(ci ? { retries: 0 } : { retries: unaryRetries });
test.describe.configure(ci ? { retries: 0 } : { retries: numberRetries });

if (ci) {
  test.describe.configure({ mode: ci ? "parallel" : "serial", retries: ci ? 0 : 2 });
}
