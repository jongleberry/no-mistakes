import type { ConfigEnv } from "vitest/config";

export default function config({ mode }: ConfigEnv) {
  return { mode, test: { retry: 0 } };
}
