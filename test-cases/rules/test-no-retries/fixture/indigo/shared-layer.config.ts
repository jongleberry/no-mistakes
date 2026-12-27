import { defineConfig } from "@playwright/test";
import { shared } from "./shared";

export default defineConfig(
  { projects: [...shared] },
  { projects: [{ name: "extra" }] },
);
