import express from "express";
export const app = express();
const { default: child } = await import("./items");
app.use("/api", child);
