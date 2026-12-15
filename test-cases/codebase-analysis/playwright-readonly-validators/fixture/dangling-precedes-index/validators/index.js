export function checkTimeouts(config) {
  if ((config.timeout ?? 0) > 60000) {
    throw new Error("timeout too high");
  }
  return config;
}
