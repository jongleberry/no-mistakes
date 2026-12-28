import express from "express";
import { PREFIX } from "./paths";
const app = express();
app.use([PREFIX], require("./named"));
