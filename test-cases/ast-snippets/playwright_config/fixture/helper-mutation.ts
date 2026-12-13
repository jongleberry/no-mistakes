const config = { projects: [{ testDir: "browser" }] };
function configure(config) {
  config.projects = [{ testDir: "desktop" }];
}
configure(config);
export default config;
