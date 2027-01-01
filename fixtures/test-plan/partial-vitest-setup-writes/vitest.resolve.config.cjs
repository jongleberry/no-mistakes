require("dotenv").config();
module.exports = { test: { setupFiles: [require.resolve("./a.js")] } };
