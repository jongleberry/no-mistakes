import { route as page, index, layout, prefix } from "@react-router/dev/routes";
import { flatRoutes } from "@react-router/fs-routes";

page("unused", "views/unused.ts");
export default [
  ...prefix("account", [
    layout("views/layout.tsx", [
      index("views/home.tsx"),
      page("profile", "views/profile.ts"),
    ]),
  ]),
  ...(await flatRoutes({ ignoredRouteFiles: ["**/*.test.ts"] })),
  ...(await flatRoutes({ rootDirectory: "posts" })),
];
