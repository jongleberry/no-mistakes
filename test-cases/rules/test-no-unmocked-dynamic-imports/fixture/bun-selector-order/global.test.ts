import "./early";
test("later", () => import("./dep"));
