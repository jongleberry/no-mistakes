import { workerProjects } from "./nested-child";
export const suiteProjects = [
  { test: { name: "web", retry: 0 } },
  ...workerProjects,
];
