```
 /\_/\
( ^-^ )
/     \
```

# scratch-api

A Rust reverse proxy and aggregation layer for scratch.mit.edu. It exposes the official API, internal site-api endpoints, and a few community-run APIs (scratchdb, ocular, aviate) behind one REST surface.

Everything runs from a single binary. No database, no config files.

## Usage

Clone the repo, then:

```sh
cargo run --release          # listens on :8080
PORT=3000 cargo run --release
```

Documentation is served at `/docs` on the running server. If you only need public data (profiles, projects, comments, search) you can skip the login part entirely.

### Logging in

Some endpoints act on your account (posting comments, loving projects, reading your inbox). For those you need a token first:

```sh
curl -X POST http://localhost:8080/api/auth/login \
  -H "content-type: application/json" \
  -d '{"username":"USER","password":"PASS"}'
```

This logs into scratch.mit.edu with your credentials and hands you back an `api_token`. Pass it as the `x-api-token` header:

```sh
curl http://localhost:8080/api/messages/count -H "x-api-token: TOKEN"
curl -X POST http://localhost:8080/api/projects/104/love -H "x-api-token: TOKEN"
```

Your password is never stored. Only the scratch session token is kept in memory, and it dies with the process.

## What you can do with it

- read any user/project/studio/forum data, search and explore feeds
- post comments, love/favorite/share projects, follow users, manage studios
- read your own inbox, filter it by message type, or pull messages+count+profile in a single request
- batch-fetch up to 50 projects or users per request for mass data collection
- proxy raw project files, costumes, sounds, thumbnails through the CDN endpoints
- inspect cloud variable logs and stats for multiplayer games

## Request pipeline

All public reads go through three layers before hitting scratch.mit.edu:

1. TTL cache - profiles 5 min, project metadata 2 min, comments/messages 15 s, search 60 s. Cache hits don't reach upstream at all.
2. In-flight coalescing - concurrent requests for the same URL share one upstream fetch.
3. Egress token bucket - per-host-class upstream rate caps (api ~8 r/s, site-api ~3 r/s, cdn ~15 r/s, third parties ~1.5 r/s). Excess requests wait rather than fail.

Writes and authenticated reads skip the cache but still pass the bucket. This keeps upstream traffic bounded regardless of client load, so mass-scanning thousands of projects through the batch endpoints is feasible without getting the server IP throttled.

## Limits

- 5 logins/min per IP
- 240 req/min per token on authenticated routes
- 120 req/min per IP on public routes
- sessions expire after 12 h, max 5000 concurrent sessions
- 2 MiB request body cap

## Known limitations

- Cloud variable writes are websocket-only upstream and can't be proxied over REST. `GET /api/cloud/ws-info` documents the wire format.
- Several endpoints rely on undocumented upstream behavior (site-api studio management, backpack, classrooms, discuss-api forum JSON). They may break if Scratch changes them.
- `/users/{user}/isfollowing/{other}` scans only the first page of followings.

## Contributing

Contributions are welcome. A few things enforced here:

- Do not use AI - PRs containing AI-generated media or code will not be accepted.
- Know what you coded - if you can't explain your own diff, it won't get merged.
- Don't spam PRs.
- Make meaningful changes - ask yourself what value the change adds.
- Use clear commit names. [Conventional Commits](https://www.conventionalcommits.org/) is a good reference.

## TODO

Important

- Implement a real websocket proxy for cloud writes (tokio-tungstenite), so `POST /api/cloud/set` actually works instead of returning 400.
- `GET /users/{user}/isfollowing/{other}` only scans the first page of followings; paginate properly.

Medium

- Add integration tests with a mock upstream (wiremock) so endpoint shapes don't regress silently.
- Some undocumented upstream endpoints (backpack, classrooms, studio management) should be verified against live responses and the dead ones pruned.

Cosmetic

- Binary name in `cargo run` output still says `scratch-api` with a dash while the crate sometimes gets called scratch_api. Pick one.
