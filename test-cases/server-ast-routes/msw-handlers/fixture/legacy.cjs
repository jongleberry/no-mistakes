const { rest } = require("msw");

module.exports = [rest.get("/old", (_, res, ctx) => res(ctx.status(200)))];
