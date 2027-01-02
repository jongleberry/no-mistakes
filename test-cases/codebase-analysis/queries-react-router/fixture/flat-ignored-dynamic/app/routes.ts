import { flatRoutes } from "@react-router/fs-routes";

const patterns = ["**/*.test.ts"];

export default flatRoutes({ ignoredRouteFiles: patterns });
