import { defineConfig } from "@playwright/test";
import { lists } from "../src/shared";

const desktop = [{ name: "desktop" }];

export default defineConfig({ projects: desktop.concat(...lists) });
