import { test as base } from "@playwright/test";
import { mergeTests } from "./wrapper";

export const test = mergeTests(base);
