"""Minimal Lavalink v4 REST + WebSocket client example.

Install dependencies with:
    pip install aiohttp
"""

import asyncio
import base64
import os

import aiohttp


LAVALINK_URL = os.getenv("LAVALINK_URL", "http://127.0.0.1:2333")
PASSWORD = os.getenv("LAVALINK_PASSWORD", "")
AUTH = aiohttp.BasicAuth("youshallnotpass", PASSWORD) if PASSWORD else None


async def main() -> None:
    async with aiohttp.ClientSession(auth=AUTH) as session:
        async with session.get(f"{LAVALINK_URL}/v4/loadtracks", params={"identifier": "https://example.com/audio.mp3"}) as response:
            response.raise_for_status()
            loaded = await response.json()

        tracks = loaded.get("data", {})
        encoded = tracks.get("encoded")
        if not encoded:
            raise RuntimeError(f"No playable track returned: {loaded}")

        async with session.ws_connect(f"{LAVALINK_URL.replace('http', 'ws')}/v4/websocket") as socket:
            await socket.send_json(
                {
                    "op": "identify",
                    "serverId": "python-example",
                    "sessionId": "main",
                    "timeout": 60_000,
                    "resumed": False,
                }
            )
            print("ready:", await socket.receive_json())

            await socket.send_json(
                {
                    "op": "play",
                    "guildId": "1234567890",
                    "track": encoded,
                    "volume": 100,
                }
            )

            async for message in socket:
                if message.type == aiohttp.WSMsgType.TEXT:
                    event = message.json()
                    print(event)
                    if event.get("type") in {"TrackEndEvent", "TrackExceptionEvent"}:
                        break


if __name__ == "__main__":
    asyncio.run(main())
