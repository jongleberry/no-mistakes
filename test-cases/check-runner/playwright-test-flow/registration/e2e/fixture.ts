import { test as base } from "@playwright/test";
import { wrap } from "./adapter";
export const test = wrap(base.extend({}));
