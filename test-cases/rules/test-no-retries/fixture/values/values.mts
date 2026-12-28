import { defineConfig } from "vitest/config";
const budget: { testTimeout: number } = { testTimeout: 5000 };
const frozen = { hookTimeout: 5000 } as const;
const retry = { count: 0 };
retry.count = 3;
const base = { delay: 10 };
const options = { retries: process.env.CI ? 2 : 0 };
const maybe = process.env.CI ? (isSlow() ? 2 : 0) : 0;
const choice = { retry: { count: maybe } };
export default defineConfig({
  test: {
    projects: [
      { test: { name: "a", ...budget } },
      { test: { name: "b", ...frozen } },
      { test: { name: "inline", ...{ isolate: true, ...budget } } },
      { test: { name: "ci", retry: process.env.CI ? 2 : undefined } },
      { test: { name: "object", retry: { count: 2 } } },
      { test: { name: "mixed", retry: process.env.CI ? process.env.RETRY : 2 } },
      { test: { name: "unknown", retry: process.env.RETRY } },
      { test: { name: "off", retry: undefined } },
      { test: { name: "zero", retry: { count: 0 } } },
      { test: { name: "getter", retry: { get count() { return 2; } } } },
      { test: { name: "unknown-first", retry: process.env.CI ? process.env.RETRY : 0 } },
      { test: { name: "unknown-last", retry: process.env.CI ? 0 : process.env.RETRY } },
      { test: { name: "unknown-off", retry: process.env.CI ? process.env.RETRY : undefined } },
      { test: { name: "written", retry } },
      { test: { name: "conditional", retry: { count: process.env.CI ? 2 : 0 } } },
      { test: { name: "spread", retry: { ...base, count: 2 } } },
      { test: { name: "fallback", retry: process.env.X ?? options.retries } },
      { test: { name: "override", retry: { count: 2, ...process.env.options } } },
      { test: { name: "short", retry: 0 ?? process.env.X } },
      { test: { name: "replace", retry: { count: 3, ...{ count: 0 } } } },
      { test: { name: "retain", retry: { count: 2, ...base } } },
      { test: { name: "nested", retry: { ...{ count: 2 && Number(+2) } } } },
      { test: { name: "alias", retry: { ...retry } } },
      { test: { name: "blocker", retry: process.env.CI ? (isSlow() ? 2 : 0) : 0 } },
      { test: { name: "comparable", retry: process.env.CI ? (process.env.CI ? 0 : 2) : 0 } },
      { test: { name: "computed", retry: { count: 2, [String('count')]: 0 } } },
      { test: { name: "shorted", retry: false && 2 } },
      { test: { name: "number", retry: Number({ count: 0, valueOf: () => 2 }) } },
      { test: { name: "unary", retry: +{ count: 0, valueOf: () => 2 } } },
      { test: { name: "constant", retry: maybe } },
      { test: { name: "prop", retry: { count: maybe } } },
      { test: { name: "obj", retry: process.env.CI ? (isSlow() ? { count: 2 } : { count: 0 }) : 0 } },
      { test: { name: "member", retry: choice.retry } },
      { test: { name: "spreadChoice", retry: { ...choice.retry } } },
      { test: { name: "memberBranch", retry: (process.env.CI ? (isSlow() ? { n: 2 } : { n: 0 }) : { n: 0 }).n } },
      { test: { name: "spreadBranch", retry: { ...(process.env.CI ? (isSlow() ? { count: 2 } : { count: 0 }) : { count: 0 }) } } },
      { test: { name: "logical", retry: process.env.CI && (isSlow() ? 2 : 0) } },
      { test: { name: "safe", retry: process.env.CI && (process.env.CI ? 0 : 2) } },
      { test: { name: "fallbackChoice", retry: { count: 2, ...(process.env.CI ? (isSlow() ? {} : { count: 0 }) : { count: 0 }) } } },
      { test: { name: "both", retry: process.env.CI ? (isSlow() ? 4 : 0) : 2 } },
      { test: { name: "replaceable", retry: process.env.CI ? 2 : process.env.RETRY, ...extra } },
      { test: { name: "impossibleType", retry: process.env.CI === true ? 2 : 0 } },
      { test: { name: "choiceObject", retry: process.env.CI ? { count: 2 } : { count: 0 } } },
      { test: { name: "offObject", retry: false && { count: 2 } } },
      { test: { name: "unaryChoice", retry: +maybe } },
      { test: { name: "numberChoice", retry: Number(maybe) } },
      { test: { name: "shortChoice", retry: (process.env.CI ? 0 : 1) && (process.env.CI ? 2 : 0) } },
      { test: { name: "overwritten", retry: { count: 2, ...{ count: process.env.RETRY } } } },
      { test: { name: "coalesced", retry: undefined ?? maybe } },
      { test: { name: "logicalOr", retry: false || maybe } },
      { test: { name: "zeroChoice", retry: process.env.CI ? (isSlow() ? 0 : 0) : 0 } },
      { test: { name: "enclosing", ...(process.env.CI ? (isSlow() ? { retry: 2 } : {}) : {}) } },
      { test: { name: "conversionOr", retry: Number({ valueOf: () => 1 }) || 2 } },
      { test: { name: "conversionAnd", retry: +{ valueOf: () => 0 } && 2 } },
    ],
  },
});
