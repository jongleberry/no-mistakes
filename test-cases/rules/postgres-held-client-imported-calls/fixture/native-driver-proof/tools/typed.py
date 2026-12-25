from __future__ import annotations

from typing import TYPE_CHECKING

if TYPE_CHECKING:
    from asyncpg import Pool


class Orders:
    def __init__(self, pool: Pool):
        self.pool = pool

    async def ship(self, order_id):
        async with self.pool.acquire() as conn:
            await conn.execute("SELECT 1", order_id)
