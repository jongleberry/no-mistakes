import { workerCleanProjects } from "./nested-child-clean";
export const suiteCleanProjects = [
  { test: { name: "web", retry: 0 } },
  ...workerCleanProjects,
];
