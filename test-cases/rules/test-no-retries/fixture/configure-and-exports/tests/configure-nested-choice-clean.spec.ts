import { test } from "@playwright/test";

const ci = Boolean(process.env.CI);
const mode = ci ? "parallel" : (ci ? "serial" : "parallel");
const invertedMode = ci ? "parallel" : (!ci ? "parallel" : "serial");
const retries = ci ? 0 : (ci ? 2 : 0);

test.describe.configure({ mode });
test.describe.configure({ mode: invertedMode });
test.describe.configure({ retries });

const envName = process.env.MODE;
const strictStrMode = envName === "ci" ? "parallel" : (envName === "ci" ? "serial" : "parallel");
const strictBoolMode = ci === true ? "parallel" : (ci === true ? "serial" : "parallel");
const strictNullMode = envName === null ? "parallel" : (envName === null ? "serial" : "parallel");
const strictUndefMode = envName === undefined ? "parallel" : (envName === undefined ? "serial" : "parallel");
const strictZeroMode = envName === 0 ? "parallel" : (envName === 0 ? "serial" : "parallel");
const strictNumMode = envName === 1 ? "parallel" : (envName === 1 ? "serial" : "parallel");
const strictDiffStrMode = envName === "ci" ? (envName === "dev" ? "serial" : "parallel") : "parallel";
const strictReversedMode = "ci" === envName ? "parallel" : ("ci" === envName ? "serial" : "parallel");
const strictNeqMode = envName !== "ci" ? "parallel" : (envName !== "ci" ? "serial" : "parallel");

test.describe.configure({ mode: strictStrMode });
test.describe.configure({ mode: strictBoolMode });
test.describe.configure({ mode: strictNullMode });
test.describe.configure({ mode: strictUndefMode });
test.describe.configure({ mode: strictZeroMode });
test.describe.configure({ mode: strictNumMode });
test.describe.configure({ mode: strictDiffStrMode });
test.describe.configure({ mode: strictReversedMode });
test.describe.configure({ mode: strictNeqMode });
