import { defineConfig } from "vitest/config";
import { shippingProjects } from "../src/barrel";

export default defineConfig({ test: { projects: [...shippingProjects] } });
