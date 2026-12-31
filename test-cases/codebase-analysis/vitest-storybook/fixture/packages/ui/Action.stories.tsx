import { expect } from 'storybook/test'
import { Action } from './index'
export default { component: Action }
export const Basic = {
  play: async ({ canvas, args }) => {
    await expect(canvas.getByRole('button')).toHaveTextContent(args.label)
  },
}
