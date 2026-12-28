const express = require("express");
const shop = express();
const prefix = process.env.BASE_PATH;
shop.use(prefix, require("./goods"));
