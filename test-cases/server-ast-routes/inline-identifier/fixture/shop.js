const express = require("express");
const shop = express();
const api = express.Router();
api.use("/items", require("./goods"));
shop.use("/api", api);
