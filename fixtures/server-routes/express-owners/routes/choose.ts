import { Router } from "express";
import { child } from "./child";
export const choose = () => {
  const router = Router();
  router.use("/inside", child);
  return flag ? router : other;
};
