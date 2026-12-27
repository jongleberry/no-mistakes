import { defineConfig } from "@playwright/test";
import { limited } from "./shared";

export default defineConfig(
  { projects: limited },
  { projects: [{ name: "swift", retries: 0 }] },
);
