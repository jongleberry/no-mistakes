import { rest } from "msw";

export const handlers = [rest.get("/legacy", (_, res, ctx) => res(ctx.status(200)))];
