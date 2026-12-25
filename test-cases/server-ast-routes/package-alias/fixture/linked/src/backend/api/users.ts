import express from "express";
import adminRouter from "@x/backend/api/admin-router";

const app = express();

app.use("/api", adminRouter);
