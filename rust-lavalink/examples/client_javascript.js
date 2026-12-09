// Example JavaScript client for rust-lavalink WebSocket API
class LavalinkClient {
    constructor(url, password) {
        this.url = url;
        this.password = password;
        this.ws = null;
    }

    async connect() {
        this.ws = new WebSocket(this.url);
        
        return new Promise((resolve, reject) => {
            this.ws.onopen = () => {
                this.identify();
                resolve();
            };
            this.ws.onerror = reject;
        });
    }

    identify() {
        this.send({
            op: "identify",
            serverId: "bot-1",
            sessionId: "main",
            timeout: 30000,
            resumed: false
        });
    }

    play(guildId, track) {
        this.send({
            op: "play",
            guildId: guildId,
            track: track
        });
    }

    stop(guildId) {
        this.send({
            op: "stop",
            guildId: guildId
        });
    }

    pause(guildId, paused) {
        this.send({
            op: "pause",
            guildId: guildId,
            paused: paused
        });
    }

    volume(guildId, volume) {
        this.send({
            op: "volume",
            guildId: guildId,
            volume: volume
        });
    }

    destroyPlayer(guildId) {
        this.send({
            op: "destroyPlayer",
            guildId: guildId
        });
    }

    send(data) {
        if (this.ws && this.ws.readyState === WebSocket.OPEN) {
            this.ws.send(JSON.stringify(data));
        }
    }

    onMessage(callback) {
        this.ws.onmessage = (event) => {
            const data = JSON.parse(event.data);
            callback(data);
        };
    }

    onClose(callback) {
        this.ws.onclose = callback;
    }
}

// Usage example
/*
const client = new LavalinkClient("ws://localhost:2333/v4/websocket", "youshallnotpass");
client.connect();
client.onMessage((data) => {
    console.log("Event:", data.type, data.guildId);
});
client.play("guild123", "encoded_track_data");
*/