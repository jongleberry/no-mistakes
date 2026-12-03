import * as baseFixtures from "./fixtures";

export * from "./fixtures";
export * from "@playwright/test";
export { expect as relayedExpect } from "./fixtures";
export const { expect: nsExpect } = baseFixtures;
