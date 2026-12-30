const setup = [];
setup.push("./a.js");
function add() { setup.push("./b.js"); }
add();
export { setup };
