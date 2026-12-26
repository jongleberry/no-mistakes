import asyncio
import shop.orders as harbor
async def render():
    return harbor.Status()
pending = render()
import shop.users as harbor
asyncio.run(pending)
