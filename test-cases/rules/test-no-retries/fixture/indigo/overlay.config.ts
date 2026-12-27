import { defineConfig } from "@playwright/test";
import { sparrow } from "./aviary";

export default defineConfig(
  { projects: [sparrow] },
  { projects: [{ name: "sparrow", retries: 0 }] },
);
