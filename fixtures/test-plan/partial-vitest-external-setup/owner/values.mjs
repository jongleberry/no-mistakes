const setup = [];
function add(name) {
  setup.push("../shared/" + name + ".ts");
}
add("setup");
export { setup };
