const setup = ["./a.js"];
setup[1] = "./b.js";
export default { test: { setupFiles: setup } };
