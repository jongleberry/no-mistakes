const make = require("./make");
module.exports = make({ transform: { ".+": "<rootDir>/wrapper.js" } });
