export function checkTimeouts(config: { timeout?: number }) {
  if ((config.timeout ?? 0) > 60_000) {
    throw new Error('timeout too high');
  }
  return config;
}
