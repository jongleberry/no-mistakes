import { withOptions } from "./theme";

const settings = { theme: "dark" };

export default withOptions(settings, function Panel() {
  return <nav>Panel</nav>; // report
});
