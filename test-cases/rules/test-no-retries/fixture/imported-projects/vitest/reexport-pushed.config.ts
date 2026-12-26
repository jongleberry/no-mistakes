import { defineConfig } from "vitest/config";
import { reexportedPushed } from "../src/reexport-pushed";

export default defineConfig({ test: { projects: [...reexportedPushed] } });
