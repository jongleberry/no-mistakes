const { Hono } = require("hono");
const app = new Hono();
var middleware;
function middleware(c, next) {
  return next();
}
app.use(middleware);
middleware = "/changed";
app.use(middleware);
module.exports = app;
function setup(local) {
  function local(c, next) {
    return next();
  }
  app.use(local);
}
setup();
