import { flatRoutes as scanRoutes } from "@react-router/fs-routes";

let dir = "routes";
dir = "pages";

export default scanRoutes({ rootDirectory: dir });
