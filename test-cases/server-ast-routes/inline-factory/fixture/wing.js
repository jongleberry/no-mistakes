const makeRouter = require("./factory");
const wing = makeRouter();
wing.use("/west", require("./rooms"));
module.exports = wing;
module.loaded = true;
