import { test } from "@playwright/test";

const ci = Boolean(process.env.CI);
const mode = ci ? "parallel" : (ci ? "serial" : "parallel");
const invertedMode = ci ? "parallel" : (!ci ? "parallel" : "serial");
const retries = ci ? 0 : (ci ? 2 : 0);

test.describe.configure({ mode });
test.describe.configure({ mode: invertedMode });
test.describe.configure({ retries });
