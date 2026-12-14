import express from "express";
import c from "./c";
import s from "./s";

const a = express.Router();

a.use("/y", c);
a.use("/a", s);

export default a;
