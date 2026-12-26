import * as hocs from "../lib/with-session";

function ProfileView() {
  return <main />;
}

export default hocs.withTheme("dark")(ProfileView);
