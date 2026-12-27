const express = require("express");
const shop = express();
shop.use(cors(), auth, require("./goods"));
