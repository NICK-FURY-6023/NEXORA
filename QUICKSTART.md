# Nexora — 5 minute me chalayein (Lavalink / NodeLink jaise)

Ye guide un logon ke liye hai jo code nahi likhte. Bas copy–paste karein.

## 1. Nexora kya hai?

Nexora ek **audio server** hai — Rust me bana, poori tarah apna.
Java (Lavalink) ya Node.js (NodeLink) install karne ki zarurat nahi.
Ek chhota sa program (~23 MB) chalao, aur uske paas:

- **Lavalink wala tareeka** — `/version`, `/nexora/loadtracks`, `/nexora/websocket`,
  `Authorization` + `User-Id` headers, `ready` / `stats` / `event` jaise messages.
- **NodeLink wala tareeka** — kai alag sources (local file, public HTTP audio,
  radio), aur apna simple `/api/v1` API jo kisi bhi language se chal sakta hai.
- **Kam RAM, tez** — diya gaya profile sirf 2 workers, 32 sessions aur cache band
  rakhta hai. Isliye purane/pchhote laptop par bhi chal jata hai.

Jo abhi nahi hai (sach ke saath): Discord voice gateway khud nahi chalata — voice
client aapka bot sambhalta hai; aur YouTube/Spotify jaise sources ke liye apna
token chahiye. Ye sab default par band hain, isliye server turant chalta hai.

## 2. Ek baar ke liye Rust install karein

Agar pehle se installed hai to ye step chhod dein.

```bash
curl https://sh.rustup.rs -sSf | sh
# terminal band karke dobara kholein, phir check karein:
rustc --version
```
`rustc 1.100.0` ya upar aana chahiye.

## 3. Server shuru karein (ek command)

Project folder me jaakar:

```bash
cd /home/nickfury6023/NEXORA/NEXORA
bash scripts/nexora-start.sh
```

Pehli baar release build me kuch minute lag sakte hain. Uske baad yese dikhega:

```
== NEXORA ==
Address : http://127.0.0.1:8080
Health  : curl -fsS http://127.0.0.1:8080/health
...
nexora server listening address=127.0.0.1:8080
```

Rokne ke liye **Ctrl+C** dabayein. Session aapke browser/terminal me hi rahega.

Pehli baar chalane par ek password banakar `data/password.txt` me save ho jata
hai (sirf aap hi padh sakte hain). Ye password har baar dobara istemal hota hai —
baar baar naya banana nahi padta.

## 4. Check karein ki sab theek chal raha hai

Browser me kholein: http://127.0.0.1:8080/health
`{"healthy":true}` dikhna chahiye.

Ya terminal me:

```bash
curl -fsS http://127.0.0.1:8080/health
curl -fsS -H "Authorization: Bearer $(cat data/password.txt)" \
  http://127.0.0.1:8080/api/v1/info
curl -fsS -H "Authorization: Bearer $(cat data/password.txt)" \
  http://127.0.0.1:8080/nexora/stats
curl -fsS -H "Authorization: Bearer $(cat data/password.txt)" \
  http://127.0.0.1:8080/version
```

Chaaron commands me bina error ke jawab aana chahiye (`/version` sirf `0.1.0` deta hai). Sab ko password chahiye — bilkul Lavalink jaise.

## 5. Apna pehla gaana bajayein (test)

`data/media` folder me koi `.wav`, `.mp3`, `.flac` ya `.ogg` file rakhein,
phir (file ka naam badlein):

```bash
NEXORA_TRACK="mero-gaana.mp3" python3 examples/bot_poc.py
```

Ye script khud password utha kar leta hai. Output me session banega, track
queue hogi, play chalega, volume set hoga — matlab poora pipeline zinda hai.

## 6. Bot ko kaise batayein (Lavalink/NodeLink style)

| Bot ko chahiye | Value |
|---|---|
| Base URL | `http://127.0.0.1:8080` |
| Password | `data/password.txt` me likha hua |
| Header | `Authorization: Bearer <password>` |
| Lavalink v4 routes | `/v4/info`, `/v4/stats`, `/v4/loadtracks`, `/v4/sessions`, `/v4/websocket` — seedha Lavalink/NodeLink client chalega |
| Lavalink version check | `GET /version` (auth ke saath) |
| Lavalink load tracks | `GET /nexora/loadtracks?identifier=<url>` |
| Lavalink WebSocket | `/nexora/websocket` + headers `Authorization`, `User-Id: 1` |
| Nexora sessions | `POST /api/v1/sessions`, fir `/api/v1/sessions/{id}/play` |
| Events | `/ws/v1/sessions/{id}` (events) aur `/ws/v1/sessions/{id}/audio` (Opus) |
| Metrics | `/nexora/stats` aur `/metrics` |

Browser se WebSocket connect nahi hoga kyunki browser custom header nahi bhej
sakta — bot/library (Discord.js, lavalink client, ya Python websocket) use karein.

## 7. Kam RAM / speed settings (badalna ho to)

Settings `deploy/nexora.lowram.toml` me hain:

- `worker_threads = 2` — CPU threads. Bade bot par 4 kar sakte hain.
- `max_sessions = 32` — kitne sessions ek saath. Zyada sessions = zyada RAM.
- `cache.enabled = false` — cache band, yani memory flat rehti hai.

Agar doosre computer se connect karna hai to launcher se pehle:

```bash
NEXORA_HOST=0.0.0.0 bash scripts/nexora-start.sh
```

Aur firewall me sirf 8080 kholein (gRPC port andar ka hai, bahar na kholein).
Agar koi purana Nexora port 9090 pakde hua hai to launcher khud 19090 par chala
jata hai aur batata bhi hai — kuch bigadta nahi.

Docker pasand ho to:

```bash
cp deploy/.env.example deploy/.env
# deploy/.env me NEXORA_SERVER_PASSWORD likhein
docker compose -f deploy/docker-compose.yml up --build -d
curl -fsS http://127.0.0.1:8080/health
```

## 8. Agar atak gaye

| Dikhta hai | Kya karein |
|---|---|
| `Address already in use` (8080) | Doosra purana server band karein, ya `NEXORA_PORT=8081` dein |
| `authorization required` | `Authorization: Bearer $(cat data/password.txt)` ka use karein |
| `no such file` gaana | File ko `data/media` me rakhein, naam exact dein |
| `cannot generate a secure credential` | `openssl` available check karein; ya `NEXORA_SERVER_PASSWORD` set karein |
| YouTube/Spotify kaam na kare | Inke liye apne token chahiye (`NEXORA_TOKEN_<NAAM>`); ye guide unke bina chalane ke liye hai |

Aur gehri technical jaankari: `README.md`, `docs/COMPARISON.md`,
`docs/COMPATIBILITY.md`, `docs/DEPLOYMENT.md`.
