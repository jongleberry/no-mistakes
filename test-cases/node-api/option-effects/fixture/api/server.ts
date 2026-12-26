import express from "express";
import { sendWelcome } from "./queue";

const app = express();
app.get("/api/orders", (request, response) => response.json({ page: request.query.page }));
app.post("/api/users", async (request, response) => {
  await sendWelcome(request.body.email);
  response.status(201).end();
});
app.listen(3000);
