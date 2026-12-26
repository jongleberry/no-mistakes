import { test } from "@playwright/test";

declare function isCI(): boolean;
let mutableCi = Boolean(process.env.CI);
if (process.env.OVERRIDE) mutableCi = false;

const callMode = isCI() ? "parallel" : (isCI() ? "serial" : "parallel");
const mutableMode = mutableCi ? "parallel" : (mutableCi ? "serial" : "parallel");
const callCleanMode = isCI() ? "parallel" : (isCI() ? "default" : "parallel");
const callRetries = isCI() ? 0 : (isCI() ? 2 : 0);

test.describe.configure({ mode: callMode });
test.describe.configure({ mode: mutableMode });
test.describe.configure({ mode: callCleanMode });
test.describe.configure({ retries: callRetries });

const envName = process.env.MODE;
const symEqMode = envName === mutableCi ? "parallel" : (envName === mutableCi ? "serial" : "parallel");
test.describe.configure({ mode: symEqMode });

const ci = Boolean(process.env.CI);
const local = !ci;
const localVsCiMode = ci ? (local === false ? "parallel" : "serial") : "parallel";
test.describe.configure({ mode: localVsCiMode });

const isCi = envName === "ci";
const nestedStrictEqMode = isCi ? "parallel" : (isCi === true ? "serial" : "parallel");
test.describe.configure({ mode: nestedStrictEqMode });
