const setup = ["./a.js"];
function add(files) { files.push("./b.js"); }
add(setup);
export default { test: { setupFiles: setup } };
