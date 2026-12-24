import Default from './passed-default';
import { Menu } from './passed';
import { Dropdown } from './passed-renamed';
export const renamed = () => <Dropdown.Label></Dropdown.Label>;
export const direct = () => <Menu.Item></Menu.Item>;
export const byDefault = () => <Default.Root></Default.Root>;
