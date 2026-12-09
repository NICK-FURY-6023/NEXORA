"""
Example Python client for rust-lavalink REST API
"""

import requests
import json

class LavalinkClient:
    def __init__(self, base_url: str, password: str):
        self.base_url = base_url
        self.headers = {
            "Authorization": password,
            "Content-Type": "application/json"
        }
    
    def get_session(self, session_id: str):
        response = requests.get(
            f"{self.base_url}/v4/sessions/{session_id}",
            headers=self.headers
        )
        return response.json()
    
    def get_player(self, session_id: str, guild_id: str):
        response = requests.get(
            f"{self.base_url}/v4/sessions/{session_id}/players/{guild_id}",
            headers=self.headers
        )
        return response.json()
    
    def update_player(self, session_id: str, guild_id: str, volume: int = None, paused: bool = None):
        data = {}
        if volume is not None:
            data["volume"] = volume
        if paused is not None:
            data["paused"] = paused
        
        response = requests.patch(
            f"{self.base_url}/v4/sessions/{session_id}/players/{guild_id}",
            headers=self.headers,
            json=data
        )
        return response.json()
    
    def connect_player(self, session_id: str, guild_id: str, channel_id: str, session_id_discord: str, token: str):
        data = {
            "channelId": channel_id,
            "sessionId": session_id_discord,
            "token": token
        }
        response = requests.post(
            f"{self.base_url}/v4/sessions/{session_id}/players/{guild_id}/connect",
            headers=self.headers,
            json=data
        )
        return response.json()
    
    def load_tracks(self, identifier: str):
        response = requests.get(
            f"{self.base_url}/v4/loadtracks",
            headers=self.headers,
            params={"identifier": identifier}
        )
        return response.json()
    
    def get_info(self):
        response = requests.get(f"{self.base_url}/v4/info", headers=self.headers)
        return response.json()
    
    def get_version(self):
        response = requests.get(f"{self.base_url}/version", headers=self.headers)
        return response.json()


# Usage example
if __name__ == "__main__":
    client = LavalinkClient("http://localhost:2333", "youshallnotpass")
    
    # Get node info
    info = client.get_info()
    print(f"Node version: {info.get('version')}")
    
    # Load tracks
    result = client.load_tracks("https://youtube.com/watch?v=dQw4w9WgXcQ")
    print(f"Loaded: {result.get('loadType')}")