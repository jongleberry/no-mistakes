import express from "express";
export const app = express();
{
  const { router } = await import("./first");
  app.use("/one", [router]);
}
{
  const { router } = await import("./second");
  app.use("/two", router);
}
