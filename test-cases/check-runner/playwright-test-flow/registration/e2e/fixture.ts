import { test as base } from "@playwright/test";
import { wrap } from "./adapter";
export const test = wrap(base.extend({}));
import { expect as check } from "@playwright/test";
export const expect = wrap(check);
