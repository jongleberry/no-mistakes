const budget = { testTimeout: 5_000, hookTimeout: 5_000 };
export const one = { test: { name: "one", ...budget } };
export const projects = [
  one,
  { test: { name: "two", ...budget } },
  { test: { name: "three", ...one.test } },
];
