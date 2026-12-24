import { lazy } from "react";
import { Button } from "@/ui";
const Modal = lazy(() => import("@/ui").then((ui) => ({ default: ui.Modal })));
export const Page = () => (
  <Button>
    <Modal />
  </Button>
);
