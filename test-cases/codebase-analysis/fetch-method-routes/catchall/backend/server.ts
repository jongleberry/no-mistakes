import express from "express";
import { handle } from "./handle";

const server = express();
server.all("*", (req, res) => handle(req, res));
