const express = require("express");
const hall = express();
hall.use("/gallery", require("./wing"));
hall.use(getPrefix(), require("./wing"));
hall.use("/unknown", require(selectWing()));
hall.use("/public", require("public-middleware"));
