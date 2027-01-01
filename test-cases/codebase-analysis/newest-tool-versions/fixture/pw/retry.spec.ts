import {test} from "@playwright/test"; test.describe.configure({ retries: [{count:1,condition:/timeout/}] }); test("retry", ({},info)=>{if(!info.retry)throw Error("timeout")})
