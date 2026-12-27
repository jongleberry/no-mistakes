const express = require("express");
const shop = express();
shop.use("/daily", require("./selection"));
