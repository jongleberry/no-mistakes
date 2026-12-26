import { defineConfig } from "@playwright/test";

const workers = 4;
const parallel = true;
const one = 1;
let mutableWorkers = 1;
mutableWorkers = 4;

export default defineConfig(
  {
    workers: one,
    fullyParallel: parallel,
    projects: [{ name: "checkout", workers: mutableWorkers }],
  },
  { workers },
);
