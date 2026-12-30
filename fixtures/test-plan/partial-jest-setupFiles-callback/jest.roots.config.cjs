const roots = ["<rootDir>/known"];
function addFolder(paths) {
  paths.push("<rootDir>/added");
}
module.exports = () => {
  addFolder(roots);
  return { roots };
};
