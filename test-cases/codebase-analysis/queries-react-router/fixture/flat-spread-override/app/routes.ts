import { flatRoutes } from "@react-router/fs-routes";

const extra = { ignoredRouteFiles: ["**/*.test.ts"] };

export default flatRoutes({ ...extra });
