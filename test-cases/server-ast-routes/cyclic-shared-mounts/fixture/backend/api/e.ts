import express from "express";
import a from "./a";

const e = express();

e.use("/z", a);

export default e;
