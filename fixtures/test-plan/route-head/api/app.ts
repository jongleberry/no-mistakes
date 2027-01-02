import express from "express";
import read from "./read";
import headers from "./headers";
import fallback from "./fallback";

const app = express();
app.use("/api", read);
app.use("/api", headers);
app.use("/api", fallback);
