const config = { projects: [{ testDir: "browser", use: {} }] };
function* items(project) {
  yield project;
}
for (const item of items(config.projects[0].use)) item.baseURL = "https://example.com";
export default config;
