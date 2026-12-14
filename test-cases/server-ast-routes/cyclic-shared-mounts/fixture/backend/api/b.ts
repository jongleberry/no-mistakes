import express from "express";
import s from "./s";

const b = express.Router();

b.use("/a", s);

export default b;
