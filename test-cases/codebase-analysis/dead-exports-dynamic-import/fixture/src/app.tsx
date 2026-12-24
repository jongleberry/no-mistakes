import { lazy } from "react";

const CheckoutPage = lazy(() => import("./checkout-page"));

export const App = () => <CheckoutPage />;
