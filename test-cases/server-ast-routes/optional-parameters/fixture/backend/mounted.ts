import express from "express";

const app = express();
const router = express.Router();

app.use("/api/members/:format?", router);
app.use("/api/members/:format", router);

router.get("/profiles", (req, res) => {
  res.json({ lang: req.query.lang });
});
