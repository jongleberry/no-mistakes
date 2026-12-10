import { test as vitest } from "vitest";

export const test = vitest;

export const suite = {
  describe(_name: string, _options: { tag: string }, register: () => void) {
    register();
  },
};
