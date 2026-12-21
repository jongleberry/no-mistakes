import { makePage } from "../../factory"
let Page = makePage()
const Wrapped = Page
Page = () => null
export default Wrapped
