import { defineConfig } from "@playwright/test";
import { sparrow, dove } from "./aviary";

export default defineConfig({ projects: [sparrow, dove] });
