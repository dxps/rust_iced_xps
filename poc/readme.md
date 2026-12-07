# Rust Fullstack PoC — iced (web) + Axum

A fullstack-Rust proof of concept running entirely in a browser tab:

- **Backend** (`backend/`): HTTP service built on [Axum](https://docs.rs/axum)
  0.8. Exposes a small REST API over a SQLite-backed `messages` table
  (migrations via [sqlx](https://docs.rs/sqlx)) and optionally serves
  the built UI assets.
- **Frontend** (`frontend/`): [iced](https://iced.rs) 0.14 compiled to
  `wasm32-unknown-unknown` and served by [trunk](https://trunkrs.dev).
  Runs on a WebGL canvas; HTTP calls use `reqwest`'s browser-fetch backend.
- **`dev.sh`**: dev launcher — builds the workspace, boots the backend,
  waits for `/health`, then starts `trunk serve` for the UI. Ctrl-C stops
  both. All output goes to stdout, timestamped, with `[be]` / `[fe]` tags.

## Layout

```
poc/
├── Cargo.toml          # cargo workspace
├── backend/            # Axum service, listens on 127.0.0.1:3001
│   ├── .env.example    # copy to .env for local config
│   ├── migrations/     # sqlx migrations (SQLite)
│   └── src/main.rs
├── frontend/           # iced 0.14 wasm app
│   ├── index.html      # trunk entry
│   ├── Trunk.toml      # trunk serve config
│   └── src/            # main.rs, app.rs, api.rs
├── dev.sh              # start backend + trunk serve
└── readme.md
```

## Prerequisites

Install once:

```bash
rustup target add wasm32-unknown-unknown
```

```bash
cargo install trunk
```

Rust MSRV 1.88 (per iced 0.14).

## Backend configuration

The backend reads its settings from CLI flags, environment variables
or a `.env` file (CLI > env > `.env` > defaults). Copy the template:

```bash
cp backend/.env.example backend/.env
```

| CLI flag         | Env var         | Default                         | Meaning                                        |
|------------------|-----------------|---------------------------------|------------------------------------------------|
| `--addr`         | `BACKEND_ADDR`  | `127.0.0.1:3001`                | Address and port to listen on.                 |
| `--ui-dir`       | `UI_DIR`        | `frontend/dist`                 | Path to built UI assets; served at `/` when it exists (with SPA fallback to `index.html`). Missing folder → API only, warning in logs. |
| `--database-url` | `DATABASE_URL`  | `sqlite://messages.db?mode=rwc` | SQLite connection URL. `?mode=rwc` creates the file on first run. Use `sqlite://:memory:` for throwaway runs. |

`backend --help` prints the same list.

## Backend API

| Method | Path              | Body                | Response                 |
|--------|-------------------|---------------------|--------------------------|
| GET    | `/health`         | —                   | `ok`                     |
| GET    | `/messages`       | —                   | `[Message, …]`           |
| POST   | `/messages`       | `{"content":"…"}`   | `Message` (201)          |
| DELETE | `/messages/{id}`  | —                   | 204 / 404                |

`Message = { id: UUID string, content: String, created_at: unix seconds }`.
Rows are listed oldest-first. CORS is wide open (any origin, any method,
any header) so a wasm page served from a different port (e.g. trunk's
`:8090` during dev) can still hit the API. Fine for a PoC — don't ship it.

Migrations in [`backend/migrations/`](backend/migrations) are run at
startup with `sqlx::migrate!`. The default DB file (`messages.db`) is
gitignored; delete it to start fresh.

## Running

### Dev (two servers, live reload)

```bash
cd poc
./dev.sh
# then open http://127.0.0.1:8090
```

Override ports with `BACKEND_ADDR=127.0.0.1:4000 FRONTEND_ADDR=127.0.0.1:5000 ./dev.sh`.
If you change the backend address, also update `API_BASE` in
[`frontend/src/app.rs`](frontend/src/app.rs).

### One port (backend serves the UI)

Build the UI, then run just the backend:

```bash
(cd frontend && trunk build --release)
```

```bash
cargo run -p backend
```

Open `http://127.0.0.1:3001`. The backend serves `frontend/dist/` at `/`
and the API under `/health` + `/messages`.

## Notes

- iced 0.14 auto-selects the `wasm_bindgen_futures` executor on
  `wasm32`, so `Task::perform(reqwest_future, Msg::…)` just works in the
  browser — no tokio runtime on the frontend.
- `reqwest` with `default-features = false, features = ["json"]` compiles
  to wasm and uses the browser's `fetch`.
- Release wasm: ~3.9 MB on disk, ~1.6 MB gzipped — see
  [`Cargo.toml`](Cargo.toml) release profile. Build it with
  `trunk build --release` from `frontend/`.
- Messages are persisted in SQLite at `DATABASE_URL`; on first startup
  the `messages` table is created and a couple of seed rows inserted.
