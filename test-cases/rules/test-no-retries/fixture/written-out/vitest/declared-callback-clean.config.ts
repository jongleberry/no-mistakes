import { defineConfig } from "vitest/config";

export default defineConfig(config);

async function config({ mode }: { mode: string }) {
  return await settings(mode);
}

function settings(mode: string) {
  return { mode, test: { retry: 0 } };
}
