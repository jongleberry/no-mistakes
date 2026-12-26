import express from "express";

const admin = express();
admin.get("/admin/users", (_request, response) => response.json([]));
admin.listen(3001);
