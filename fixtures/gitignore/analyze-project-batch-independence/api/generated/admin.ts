import express from "express";

const admin = express();
admin.get("/api/admin", (_request, response) => response.json([]));
