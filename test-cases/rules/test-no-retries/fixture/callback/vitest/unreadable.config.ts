import { defineConfig } from "vitest/config";
import { shared } from "../src/shared";

export default defineConfig(({ mode }) => shared);
