import { test as base, mergeTests as combine } from "@playwright/test";
import { bird } from "./bird";

const wing = base.extend<{ wing: string }>({ wing: "silver" });
export const test = combine(bird, wing);
