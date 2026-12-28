const express = require("express");
const shop = express();
let prefix = () => {};
prefix = process.env.BASE_PATH;
shop.use(prefix, require("./goods"));
