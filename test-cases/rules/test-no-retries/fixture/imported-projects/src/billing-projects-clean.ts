const defaults = { testTimeout: 5000 };
export const billingCleanProjects = [
  { test: { ...defaults, name: "billing", retry: 0 } },
] satisfies unknown[];
