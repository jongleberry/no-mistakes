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
const nightly = Boolean(process.env.NIGHTLY);
const both = ci && nightly;
const opaqueMode = ci ? "parallel" : (both ? "serial" : "parallel");
test.describe.configure({ mode: opaqueMode });

const rawCi = process.env.CI;
const falsyEqEmptyMode = rawCi ? "parallel" : (rawCi === "" ? "serial" : "parallel");
test.describe.configure({ mode: falsyEqEmptyMode });

const rawFlag = process.env.FLAG;
const rawBoolNeqMode = rawFlag !== true ? (rawFlag === false ? "parallel" : "serial") : "parallel";
test.describe.configure({ mode: rawBoolNeqMode });
