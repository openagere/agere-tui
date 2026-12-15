# agere-vibe-bridge

Standalone ATP-to-Agere-Vibe adapter binary. It keeps `agere` free of vendor
compatibility layers while allowing `agere-tui` to connect to a real
`agere-vibe` `vibe-app-server` for integration and regression testing.

```text
agere-tui  <--ATP (stdio)-->  agere-vibe-bridge  <--Vibe JSON-RPC-->  vibe-app-server
```

## Build and test

```sh
cargo test --manifest-path bridges/agere-vibe-bridge/Cargo.toml
cargo build --manifest-path bridges/agere-vibe-bridge/Cargo.toml
```

## Run against installed `vibe-app-server`

```sh
export AGERE_APP_SERVER_CMD="$HOME/.local/bin/vibe-app-server --cli-plugins"
agere-tui --server-cmd "./bridges/agere-vibe-bridge/target/debug/agere-vibe-bridge"
```

`AGERE_*` variables reach `vibe-app-server` under their `VIBE_*` names, which is what it reads.
