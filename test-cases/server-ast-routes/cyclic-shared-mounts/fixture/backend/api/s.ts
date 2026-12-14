import express from "express";

const s = express.Router();

s.get("/leaf", getLeaf);

export default s;

function getLeaf() {}
