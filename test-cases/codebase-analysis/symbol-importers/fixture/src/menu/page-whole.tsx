import { Menu } from './ui';
export const Page = ({ part }: { part: 'Item' | 'Label' }) => {
  const Part = Menu[part];
  return (
    <Menu.Root>
      <Part />
    </Menu.Root>
  );
};
