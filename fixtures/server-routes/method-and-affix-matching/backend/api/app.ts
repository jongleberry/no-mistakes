import express from "express";
import { docsMd } from "./docs-md";
import { docsAny } from "./docs-any";

const app = express();
app.use("/api/docs", docsMd);
app.use("/api/docs", docsAny);
export { app };
