import { defineConfig } from "@playwright/test";
import { excessive } from "./shared";

export default defineConfig(
  { projects: excessive },
  { projects: [{ name: "swift", retries: 0 }] },
);
