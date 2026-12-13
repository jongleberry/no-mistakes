const project = { testDir: "browser" };
project.testDir = "mobile";
export default { get testDir() { return "unused"; }, projects: [project] };
