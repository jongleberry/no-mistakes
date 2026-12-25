import { mergeConfig } from "vitest/config";
import type { ConfigEnv } from "vitest/config";

export default function config({ mode }: ConfigEnv) {
  return mergeConfig({ mode }, { test: { retry: 3 } });
}
