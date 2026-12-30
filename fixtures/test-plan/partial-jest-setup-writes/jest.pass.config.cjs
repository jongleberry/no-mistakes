const setup = ["./a.js"];
function add(files) { files.push("./b.js"); }
add(setup);
module.exports = { setupFiles: setup };
