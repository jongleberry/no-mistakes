import { defineConfig } from "vitest/config";
import { stations } from "./stations";

export default defineConfig({ test: { projects: [...stations] } });
