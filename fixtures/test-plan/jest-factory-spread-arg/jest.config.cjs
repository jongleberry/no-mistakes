const make = require("./jest.factory.cjs");
module.exports = make(...[{ setupFiles: ["./setup.js"] }]);
