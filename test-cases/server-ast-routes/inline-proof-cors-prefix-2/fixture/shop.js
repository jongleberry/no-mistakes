const express = require("express");
const shop = express();
shop.use(cors(), require("./goods"));
