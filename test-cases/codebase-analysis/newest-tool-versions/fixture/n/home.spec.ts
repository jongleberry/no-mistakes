import {test,expect} from "@playwright/test"; test("home",async({request})=>expect(await (await request.get("http://127.0.0.1:39471/")).text()).toBe("proxy ran"))
