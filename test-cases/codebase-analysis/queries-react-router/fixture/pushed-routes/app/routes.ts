import { route, layout } from "@react-router/dev/routes";
const nested = [];
nested.push(route("nested", "routes/nested.tsx"));
const routes = [layout("views/layout.tsx", nested)];
routes.push(route("login", "routes/login.tsx"));
export default routes;
