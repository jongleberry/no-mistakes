import express from "express";
import { ACCOUNT_PATH } from "./paths";

const app = express();
const router = express.Router();

app.use("/api", router);
const endpoint = router.route(ACCOUNT_PATH);
endpoint.get(handler);
