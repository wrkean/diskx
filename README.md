# diskx

A keyboard-driven TUI treemap disk analyzer built with Rust and Ratatui.

`diskx` scans a directory, renders its disk usage as a squarified treemap in
the terminal, and lets you navigate, inspect, and delete files without leaving
the keyboard.

## Requirements

- Linux or macOS
- Rust toolchain (edition 2024; tested with rustc 1.99.1)

## Build and run

```bash
cargo build
cargo run -- [PATH] [--cwd-file FILE]
```

`PATH` defaults to `.`.

## Development

```bash
cargo fmt --check
cargo clippy --all-targets --all-features -- -D warnings
cargo test
```

## License

MIT
