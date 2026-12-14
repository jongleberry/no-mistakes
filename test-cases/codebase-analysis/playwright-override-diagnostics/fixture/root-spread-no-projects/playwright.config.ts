const envConfig = (globalThis as { envConfig?: { testDir: string } }).envConfig;

export default {
  ...envConfig,
};
