import { defineConfig } from "vite";

export default defineConfig({
  optimizeDeps: {
    include: ["widgets > items", "widgets > orders"],
  },
});
