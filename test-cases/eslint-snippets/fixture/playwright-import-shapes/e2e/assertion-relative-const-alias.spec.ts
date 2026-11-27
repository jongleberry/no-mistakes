declare const loc: unknown;

import { expect } from "./fixtures";
const check = expect;
check(loc).toBeVisible({ timeout: 30000 });
