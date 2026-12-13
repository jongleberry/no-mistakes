const directory = "browser";
console.log(directory);
function projects(directory = "mobile") {
  return [{ testDir: directory }];
}
export default { projects: projects() };
