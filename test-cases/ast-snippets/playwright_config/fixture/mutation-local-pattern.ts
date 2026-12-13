const config = { projects: [{ testDir: "browser" }] };
function use({ projects }) { projects.pop(); }
use(config);
export default config;
