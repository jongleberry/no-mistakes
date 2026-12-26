import { getRetry } from "./factory";
export const projectProjects = [
  { test: { name: "approved-suite", retry: 2 } },
  { test: { name: "approved-suite", retry: getRetry() } },
  { test: { name: "unexcused-suite", retry: 2 } },
];
