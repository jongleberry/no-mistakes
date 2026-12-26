import { makeProject } from "./helpers";
export const mixedProjects = [
  { test: { name: "unit", retry: 0 } },
  makeProject("search"),
];
