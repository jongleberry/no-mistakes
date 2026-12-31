import * as Router from "@tanstack/react-router";
import { createFileRoute, Link, type RouteProps } from "@tanstack/react-router";

const factoryAlias = createFileRoute;
const nonFactoryValue = 1;
const nonCallInit = (() => ({}))();
const nonFactoryMember = Router.Link;
export const helperRoute = createFileRoute("/variants-helper")({});
export const ReexportRoute = factoryAlias("/variants")({});

const LocalRoute = createFileRoute("/variants")({});
export { LocalRoute as "Route" };

export type VariantProps = { id: string };
export type { VariantProps as PublicVariantProps };

export { factoryAlias, nonFactoryValue, nonCallInit, nonFactoryMember, Link };
export type { RouteProps };
