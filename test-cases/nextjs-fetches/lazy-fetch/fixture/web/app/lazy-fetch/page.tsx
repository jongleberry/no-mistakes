import { lazy } from "react";

const LazyFetch = lazy(() => import("../../components/LazyFetch").then((module) => ({ default: module.LazyFetch })));

export default function LazyFetchPage() {
  return <LazyFetch />;
}
