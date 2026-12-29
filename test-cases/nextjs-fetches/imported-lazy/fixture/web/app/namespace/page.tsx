import * as Components from "../../components/lazy.js";
export default function Page() { return <Components.Chart />; }

function Shadow(Components) { return <Components.default />; }
const Local = { Chart: Components.default };
function Ordinary() { return <Local.Chart />; }
