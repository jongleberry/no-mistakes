import express from "express";

const app = express();
app.head("/api/health", (_req, res) => {
  res.end();
});
export { app as healthHead };
