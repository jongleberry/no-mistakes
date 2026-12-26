import { withOrchard } from 'orchard-tools'
const orchard = {
  basePath: process.env.APP_MOUNT,
}
export default withOrchard(orchard)
