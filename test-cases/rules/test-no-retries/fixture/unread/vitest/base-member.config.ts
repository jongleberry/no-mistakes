import { defineConfig } from "vitest/config";
import base from "./shared-base.config";

export default defineConfig({ test: base.ci });
