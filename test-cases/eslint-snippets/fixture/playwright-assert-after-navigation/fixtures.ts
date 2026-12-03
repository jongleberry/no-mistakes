import { expect as baseExpect } from "@playwright/test";

export { expect } from "@playwright/test";
export const configuredExpect = baseExpect.configure({ timeout: 5000 });
export { baseExpect as localAliasExpect };
export const { expect: destructuredExpect } = require("@playwright/test");
