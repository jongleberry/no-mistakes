const budget = { hookTimeout: 5000 } as const;
const one = { test: { name: "a", ...budget } };
export const projects = [
  one,
  { test: { ...one.test, name: "b" } },
  { test: { name: "mixed", retry: process.env.X || 2 } },
];
