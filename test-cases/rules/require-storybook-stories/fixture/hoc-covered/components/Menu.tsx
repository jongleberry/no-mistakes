import { observer } from "view-store";

function MenuView() {
  return <ul />;
}

export const Menu = observer(MenuView);
