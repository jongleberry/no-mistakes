const projects = ["./known"];
module.exports = () => {
  Object.assign(projects, { 1: "./added" });
  return { projects };
};
