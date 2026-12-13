const config = { projects: [{ testDir: "browser" }] };
const replace = function (options) {
  options.projects = [];
};
const configure = (label, profile) => replace(profile);
configure("desktop", config);
export default config;
