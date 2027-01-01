import { Component as Decorate } from "@angular/core"
@Decorate({ templateUrl: "./frame.html", styleUrls: ["./border.scss", `./shade.css`] })
export class Frame {}

const options = { templateUrl: "./ignored.html" }
function Component(_options: object) { return () => {} }
@Component({ styleUrls: ["./ignored.css"] })
class Unrelated {}
