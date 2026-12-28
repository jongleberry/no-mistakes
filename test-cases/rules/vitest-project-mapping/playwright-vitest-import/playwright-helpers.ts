export function createConfig(options: { retries: number }) {
  return { ...options, testDir: process.env.SPEC_DIR };
}
export function validateTimeouts<T>(config: T): T {
  return config;
}
