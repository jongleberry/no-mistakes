import { Button, Modal } from "@/ui";
const Dialog = Modal;
export const Page = () => (
  <Button as={Dialog}>
    <Dialog />
  </Button>
);
