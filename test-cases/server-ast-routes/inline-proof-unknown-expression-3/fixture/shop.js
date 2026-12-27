const express = require("express");
const shop = express();
shop.use("/market", require("./auth"), require("./goods"));
