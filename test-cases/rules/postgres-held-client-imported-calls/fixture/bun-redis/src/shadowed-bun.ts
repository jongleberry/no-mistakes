const Bun = {
  redis: {
    async get(key: string) {
      return `local:${key}`;
    },
  },
};

export async function readShadowedModuleCache(key: string) {
  return Bun.redis.get(key);
}
