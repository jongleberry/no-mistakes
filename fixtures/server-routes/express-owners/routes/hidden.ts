import { Router } from "express";
export const hidden = Router();
hidden.get("/hidden", handler);
