import { buildEntry } from "./factory";
export const configProjects = [
  { test: { name: "gamma", retry: 2 } },
  buildEntry("gamma-dynamic"),
];
