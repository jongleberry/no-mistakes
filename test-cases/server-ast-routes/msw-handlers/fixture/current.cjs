const { http, HttpResponse } = require("msw");

module.exports = [http.get("/current", () => HttpResponse.text("ok"))];
