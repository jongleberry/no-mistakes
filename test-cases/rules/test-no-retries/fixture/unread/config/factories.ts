import { baseOptions } from "../src/options";

export function createChoice() {
  return process.env.CI ? { retries: 2, workers: 1 } : { retries: 0 };
}

export const createClean = () => (process.env.CI ? { retries: 0 } : {});

export const createPart = () => {
  return { ...baseOptions, workers: 4 };
};
