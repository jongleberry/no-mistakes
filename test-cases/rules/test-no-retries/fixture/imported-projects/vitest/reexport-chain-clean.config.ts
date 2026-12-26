import { defineConfig } from "vitest/config";
import { ordersProjects } from "../src/barrel-clean";

export default defineConfig({ test: { projects: [...ordersProjects] } });
