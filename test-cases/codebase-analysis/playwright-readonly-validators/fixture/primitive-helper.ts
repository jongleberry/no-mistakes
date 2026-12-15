function wrap(value) {
  return value;
}
const config = { testDir: "browser" };
function* dirs(directory) {
  yield directory;
}
Array.from(dirs(config.testDir));
export default wrap(config);
