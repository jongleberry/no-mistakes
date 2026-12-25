import { lazy } from "react";

const Body = lazy(() => import("../../ui/Loader"));

export default function Page() {
  return <Body />;
}
