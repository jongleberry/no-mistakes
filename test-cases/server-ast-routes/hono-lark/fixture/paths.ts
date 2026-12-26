import { Hono } from "hono";
import save from "./handlers.ts";

const dynamicPath = String("/thicket");
const branch = String("reed");
export const paths = new Hono()
  .get("/perch", save)
  .get(dynamicPath)
  .post(save)
  .get("/willow")
  .use(`/marsh/${branch}`, save)
  .patch(save)
  .get("/brook", save);
