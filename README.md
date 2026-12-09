# Pack Server

Performant Minecraft Resource Pack Server written in Rust. Created for my own projects, then open sourced.

Drop `.zip` resource packs into a folder and the server hosts them by SHA-1 hash, so the URL changes whenever a pack's
content does and clients never load a stale cached copy. Every download is logged so you can see who fetched what, and
whether they got the whole pack.

## Features

- Serves packs at `/pack/<sha1>.zip`, with the SHA-1 and a stable UUID computed for each pack at startup
- Hot reload of packs and config from the console, with a log of what was added, removed or changed
- Per-download analytics: player, client IP, Minecraft version, bytes sent and whether the download completed
- Interactive console for listing packs, reloading, stats and health
- Ships as a single static Linux binary that runs in Pterodactyl or any other container

## Quick start

1. Download `pack-server` from the latest release, or [build it yourself](#building).
2. Put your packs in a `packs/` folder next to the binary. The server won't start without this folder.
3. Run it:

   ```sh
   chmod +x pack-server
   ./pack-server
   ```

On first run it writes a default `config.toml`, then loads every `.zip` in `packs/`. Type `list` in the console to see
each pack's download URL.

## Configuration

`config.toml` lives in the working directory:

```toml
port = 1234
public_url = "http://example.com:1234"
ip_header = ""
```

| Key          | Description                                                                                                                                                                                            |
|--------------|--------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------|
| `port`       | Port to listen on, on all interfaces. A change takes effect only after a restart.                                                                                                                      |
| `public_url` | Base URL players reach the server at, used by `list` to print download links. No trailing slash.                                                                                                       |
| `ip_header`  | Header to read the client IP from when running behind a reverse proxy, e.g. `X-Forwarded-For`. The last entry is used. Leave empty when clients connect directly, otherwise clients can fake their IP. |

`reload` re-reads everything except `port`.

## Using it with Minecraft

Point `server.properties` at the pack's URL and hash, both shown by `list`:

```properties
resource-pack=http://example.com:1234/pack/<sha1>.zip
resource-pack-sha1=<sha1>
```

Because the URL contains the hash, update both lines whenever you replace a pack.

## Reverse Proxying Requests

If you simply run a Cloudflare Tunnel, you can proxy traffic directly to the resource pack server, protecting your
servers back-end ip address.

## HTTP endpoints

| Path                   | Response                                                |
|------------------------|---------------------------------------------------------|
| `GET /`                | `Hello from pack-server`                                |
| `GET /health`          | `OK`, for uptime checks                                 |
| `GET /pack/<sha1>.zip` | The pack file, or `404` if no loaded pack has that hash |

## Console commands

| Command        | Description                                                                                                                                  |
|----------------|----------------------------------------------------------------------------------------------------------------------------------------------|
| `list`         | Show every loaded pack with its size, SHA-1, UUID and download URL                                                                           |
| `reload`       | Re-read `config.toml` and the `packs/` folder. If the folder can't be read, the current packs stay loaded.                                   |
| `stats <days>` | Requests, completed downloads, errors, unique players, data sent and average duration over the last `<days>` days, plus a per-pack breakdown |
| `recent <n>`   | The last `<n>` requests                                                                                                                      |
| `health`       | The server's memory usage                                                                                                                    |
| `quit`         | Close the console                                                                                                                            |

## Analytics

Each request to `/pack/...` adds one JSON line to `analytics.jsonl` in the working directory:

```json
{
    "time": "2026-12-09T17:14:02.123456789Z",
    "sha1": "…",
    "pack": "MyPack",
    "pack_uuid": "…",
    "status": 200,
    "bytes": 5242880,
    "complete": true,
    "duration_ms": 412,
    "ip": "203.0.113.7",
    "player": "Steve",
    "player_uuid": "…",
    "version": "1.21.4",
    "user_agent": "Minecraft Java/1.21.4"
}
```

Player name, UUID and version come from the headers the Minecraft client sends with pack downloads. A download counts as
`complete` only when every byte reached the client. `stats` and `recent` read this file. Delete it to reset the history.

## Pterodactyl

The release binary is statically linked, so it runs on any generic Debian or Alpine egg image.

1. Upload `pack-server` and a `packs/` folder to `/home/container`.
2. Set the startup command to `chmod +x pack-server && ./pack-server`.
3. Start the server once to generate `config.toml`, then set `port` to the port Pterodactyl allocated and `public_url`to
   the address players use.

## Building

Requires Rust 1.85 or newer (edition 2024).

```sh
cargo build --release
```

To build the static Linux binary, from any OS including Windows:

```sh
rustup target add x86_64-unknown-linux-musl
cargo build --release --target x86_64-unknown-linux-musl
```

The binary ends up in `target/x86_64-unknown-linux-musl/release/pack-server`. `.cargo/config.toml` makes Rust link it
with its own bundled linker, so no extra tools are needed.

GitHub Actions builds the Linux binary on every push and pull request. Pushing a `v*` tag publishes a release with the
binary attached.

## License

[MIT](LICENSE)
