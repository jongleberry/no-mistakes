const express = require("express");
const pier = express.Router();
const quay = express.Router();
pier.get("/rafts", list);
quay.get("/boats", list);
module.exports = pier;
module["exports"] = quay;
