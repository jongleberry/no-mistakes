const makeRouter = require("./factory");
const rooms = makeRouter();
rooms.get("/art", list);
module.exports = rooms;
