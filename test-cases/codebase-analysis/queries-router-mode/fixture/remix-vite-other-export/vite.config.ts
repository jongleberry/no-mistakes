import * as remixDev from "@remix-run/dev";
import { defineConfig } from "vite";

export default defineConfig(() => ({
  define: { HAS_HELPER: Boolean(remixDev.installGlobals) },
}));
