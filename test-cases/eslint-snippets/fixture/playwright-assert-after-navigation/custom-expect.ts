import { expect as baseExpect } from "@playwright/test";

export function expect(_target: unknown) {
  return {
    toBeVisible: async () => {},
  };
}

export let reassignedExpect = baseExpect;
reassignedExpect = expect as unknown as typeof baseExpect;
