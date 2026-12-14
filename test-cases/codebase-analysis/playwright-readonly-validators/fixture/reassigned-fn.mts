export function validate(config: { testDir?: string }) {
  return config;
}
// @ts-expect-error synthetic live-binding reassignment
validate = (config: { testDir?: string }) => {
  config.testDir = './mobile';
  return config;
};
