const express = require("express");
const app = express();
app.use([process.env.PREFIX], require("./alpha"));
app.use([["/api"]], require("./beta"));
app.use([require("./prefix")], require("./nested"));
app.use([cors(), [function guard(req, res, next) { next(); }]], require("./guarded"));
app.use([cors()], require("./inline"));
