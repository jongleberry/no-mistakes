export let validate = (config: { testDir?: string }) => config;
validate = (config: { testDir?: string }) => {
  config.testDir = './mobile';
  return config;
};
