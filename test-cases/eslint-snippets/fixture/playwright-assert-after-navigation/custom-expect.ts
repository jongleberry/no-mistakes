import { expect as baseExpect } from "@playwright/test";
import * as pwNs from "@playwright/test";
import * as missingNs from "./does-not-exist";

export function expect(_target: unknown) {
  return {
    toBeVisible: async () => {},
  };
}

export let reassignedExpect = baseExpect;
reassignedExpect = expect as unknown as typeof baseExpect;

export { expect as missingExpect } from "./does-not-exist";
export const { expect: localObjExpect } = { expect: baseExpect };
export const { expect: defaultedExpect = baseExpect } = pwNs;
export const { expect: missingNsExpect } = missingNs;
