import express from "express";
import { docsAny } from "./docs-any";
import { docsMd } from "./docs-md";

const app = express();
app.use("/api/docs", docsAny);
app.use("/api/docs", docsMd);
export { app };
