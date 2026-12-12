import { test as base } from "@playwright/test";

export const test = base.extend({});
export const popupEvent = "popup";
export async function buildRegistrar() {
  return test;
}
