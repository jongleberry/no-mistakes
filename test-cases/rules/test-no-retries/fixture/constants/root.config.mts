import { defineConfig } from "vitest/config";
import type { Budget } from "./types.mts";
import { external, externalRetry } from "./third.mts";
const literal = { testTimeout: 5000 };
const literalRetry = { testTimeout: 5000, retry: 2 };
const frozen = { testTimeout: 5000 } as const;
const frozenRetry = { testTimeout: 5000, retry: 2 } as const;
const checked = { testTimeout: 5000 } satisfies Budget;
const checkedRetry = { testTimeout: 5000, retry: 2 } satisfies Budget;
const typed: Budget = { testTimeout: 5000 };
const typedRetry: Budget = { testTimeout: 5000, retry: 2 };
const base = { testTimeout: 5000 };
const nested = { isolate: true, ...base };
const baseRetry = { testTimeout: 5000, retry: 2 };
const nestedRetry = { isolate: true, ...baseRetry };
const env = { testTimeout: process.env.CI ? 5000 : 1000 };
const envRetry = { testTimeout: process.env.CI ? 5000 : 1000, retry: 2 };
const member = { test: { testTimeout: 5000 } };
const memberRetry = { test: { testTimeout: 5000, retry: 2 } };
const named = { test: { testTimeout: 5000 } };
const namedRetry = { test: { testTimeout: 5000, retry: 2 } };
export const exposed = { testTimeout: 5000 };
export const exposedRetry = { testTimeout: 5000, retry: 2 };
let reassigned = { testTimeout: 5000 };
reassigned = { testTimeout: 5000 };
let reassignedRetry = { testTimeout: 5000, retry: 2 };
reassignedRetry = { testTimeout: 5000, retry: 2 };
const mutated = { testTimeout: 5000 };
mutated.retry = 3;
const mutatedRetry = { testTimeout: 5000, retry: 2 };
mutatedRetry.retry = 3;
const escaped = { testTimeout: 5000 };
change(escaped);
const escapedRetry = { testTimeout: 5000, retry: 2 };
change(escapedRetry);
const factory = makeBudget({ testTimeout: 5000 });
const factoryRetry = makeBudget({ testTimeout: 5000, retry: 2 });
const unknown = { retry: process.env.RETRY };
export default defineConfig({ test: { projects: [
  { test: { ...literal } },
  { test: { ...literalRetry } },
  { test: { ...frozen } },
  { test: { ...frozenRetry } },
  { test: { ...checked } },
  { test: { ...checkedRetry } },
  { test: { ...typed } },
  { test: { ...typedRetry } },
  { test: { ...nested } },
  { test: { ...nestedRetry } },
  { test: { ...env } },
  { test: { ...envRetry } },
  { test: { ...member.test } },
  { test: { ...memberRetry.test } },
  named,
  namedRetry,
  { test: { ...exposed } },
  { test: { ...exposedRetry } },
  { test: { ...external } },
  { test: { ...externalRetry } },
  { test: { ...reassigned } },
  { test: { ...reassignedRetry } },
  { test: { ...mutated } },
  { test: { ...mutatedRetry } },
  { test: { ...escaped } },
  { test: { ...escapedRetry } },
  { test: { ...factory } },
  { test: { ...factoryRetry } },
  { test: { ...unknown } },
] } });
