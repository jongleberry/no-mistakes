const express = require("express");
const desk = express();
let prefix = "/fleet";
desk.use(prefix, require("./hub"));
prefix = "/later";
desk.use("/maybe", require("./alternate"));
