# Rust Fullstack PoC — iced (web) + Axum

A fullstack-Rust proof of concept running entirely in a browser tab:

- **Backend** (`backend/`): HTTP service built on [Axum](https://docs.rs/axum)
  0.8, exposing a small REST API over an in-memory list of messages.
- **Frontend** (`frontend/`): [iced](https://iced.rs) 0.14 compiled to
  `wasm32-unknown-unknown` and served by [trunk](https://trunkrs.dev).
  Runs on a WebGL canvas; HTTP calls use `reqwest`'s browser-fetch backend.
- **`dev.sh`**: one-shot launcher — builds the workspace, boots the backend,
  waits for `/health`, then starts `trunk serve` for the UI. Ctrl-C stops both.

## Layout

```
poc/
├── Cargo.toml          # cargo workspace
├── backend/            # Axum service, listens on 127.0.0.1:3001
│   └── src/main.rs
├── frontend/           # iced 0.14 wasm app
│   ├── index.html      # trunk entry
│   ├── Trunk.toml      # trunk serve config
│   └── src/
│       ├── main.rs
│       └── api.rs      # reqwest HTTP client
├── dev.sh              # start backend + trunk serve
└── .dev-logs/          # backend.log / frontend.log (created on first run)
```

## Prerequisites

Install once:

```bash
rustup target add wasm32-unknown-unknown
cargo install trunk
```

Rust MSRV 1.88 (per iced 0.14).

## Backend API

| Method | Path              | Body                | Response                 |
|--------|-------------------|---------------------|--------------------------|
| GET    | `/health`         | —                   | `ok`                     |
| GET    | `/messages`       | —                   | `[Message, …]`           |
| POST   | `/messages`       | `{"content":"…"}`   | `Message` (201)          |
| DELETE | `/messages/{id}`  | —                   | 204 / 404                |

`Message = { id: UUID, content: String }`. CORS is wide open (any origin,
any method, any header) so the wasm page served from `:8090` can call the
backend on `:3001` directly. That's fine for a PoC — don't ship it.

## Run

```bash
cd poc
./dev.sh
# then open http://127.0.0.1:8090
```

Override ports with `BACKEND_ADDR=127.0.0.1:4000 FRONTEND_ADDR=127.0.0.1:5000 ./dev.sh`.
If you change the backend address, also update `API_BASE` in
[`frontend/src/main.rs`](frontend/src/main.rs).

Logs stream to `poc/.dev-logs/`.

## Notes

- iced 0.14 auto-selects the `wasm_bindgen_futures` executor on
  `wasm32`, so `Task::perform(reqwest_future, Msg::…)` just works in the
  browser — no tokio runtime on the frontend.
- `reqwest` with `default-features = false, features = ["json"]` compiles
  to wasm and uses the browser's `fetch`.
- The wasm bundle is large in dev (~40 MB uncompressed); flip
  `release = true` in `frontend/Trunk.toml` and rebuild for a slimmer,
  wasm-opt'd bundle.
- The backend stores state only in memory; restarting it resets everything.
