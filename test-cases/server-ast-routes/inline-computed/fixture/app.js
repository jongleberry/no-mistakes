const express = require("express");
const port = express();
port.use("/lake", require("./pier"));
port.use("/tide", require("./tide"));
