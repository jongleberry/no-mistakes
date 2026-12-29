exports.launch = function launch() { return 42; };
exports.again = () => require("./index.cjs").launch();
