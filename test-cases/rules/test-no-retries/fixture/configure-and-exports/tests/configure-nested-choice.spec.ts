import { test } from "@playwright/test";

const ci = Boolean(process.env.CI);
const nightly = Boolean(process.env.NIGHTLY);
const sameCondReachable = ci ? "parallel" : (ci ? "parallel" : "serial");
const distinctCondReachable = ci ? "parallel" : (nightly ? "serial" : "parallel");
const distinctRetries = ci ? 0 : (nightly ? 2 : 0);

test.describe.configure({ mode: sameCondReachable });
test.describe.configure({ mode: distinctCondReachable });
test.describe.configure({ retries: distinctRetries });

const envName = process.env.MODE;
const strictOtherStrMode = envName !== "ci" ? (envName === "dev" ? "serial" : "parallel") : "parallel";
test.describe.configure({ mode: strictOtherStrMode });
