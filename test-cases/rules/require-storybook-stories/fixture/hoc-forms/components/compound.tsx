import { Label } from "./Icon";

const CardRoot = () => <section />;
const Header = () => <header />;
const settings = { dense: true };

export const Card = Object.assign(CardRoot, { Header });
export const Tag = Object.assign(Label, { Header });
export const Settings = Object.assign(settings, { wide: false });
