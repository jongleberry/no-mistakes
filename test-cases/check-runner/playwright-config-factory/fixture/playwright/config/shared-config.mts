import { createPlaywrightConfig } from '@synthetic/tooling/playwright';

const defaults = { timeout: 30_000 };

export function createAppPlaywrightConfig<T extends Record<string, unknown>>(options: T): T {
  return createPlaywrightConfig({ ...defaults, ...options });
}

export function validateTimeouts<
  T extends { timeout?: number; projects?: Array<{ timeout?: number }> },
>(config: T): T {
  if ((config.timeout ?? 0) > 60_000) {
    throw new Error('Playwright timeout exceeds 60s');
  }
  if (Array.isArray(config.projects)) {
    for (const project of config.projects) {
      if ((project.timeout ?? 0) > 60_000) {
        throw new Error('Playwright project timeout exceeds 60s');
      }
    }
  }
  return config;
}

export function mutateProjects<T extends { projects?: unknown[] }>(config: T): T {
  config.projects = [];
  return config;
}
