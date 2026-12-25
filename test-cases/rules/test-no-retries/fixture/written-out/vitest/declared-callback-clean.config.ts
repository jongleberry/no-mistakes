import { defineConfig } from "vitest/config";

export default defineConfig(config);

async function config({ mode }: { mode: string }) {
  return mode === "ci" ? await settings() : { mode };
}

function settings() {
  return { test: { retry: 0 } };
}
