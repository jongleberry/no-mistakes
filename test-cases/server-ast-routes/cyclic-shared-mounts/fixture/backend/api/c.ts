import express from "express";
import a from "./a";
import b from "./b";

const c = express.Router();

c.use("/x", a);
c.use("/x", b);

export default c;
