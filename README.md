# Tearsheet

A light library for drawing references, written in Rust, with a small Chrome extension. Save the picture or video frame you are looking at with one key, find it again by describing it, by colour or by likeness, and lay pictures out on boards that open beside your painting in Smock, and practise drawing against the clock. Everything stays on your computer. Linux first; the code is kept ready for Windows. English and Vietnamese.

Hướng dẫn tiếng Việt: [HUONG-DAN.md](HUONG-DAN.md)

## Build

You need Rust 1.95 or newer from https://rustup.rs. On Ubuntu or Zorin also: `sudo apt install build-essential pkg-config`.

```sh
cargo run --release              # start it
cargo test                       # the quick checks
packaging/linux.sh               # dist/tearsheet-VERSION-linux-x86_64.tar.gz
```

For quicker builds while changing things: `cargo run --profile fast`. The extension has tests of its own: see the top of `tools/extension-test.mjs`.

## The search model

`tearsheet-model-1.bin` (214 MB) isn't in this repository. The package that ends in `-full` holds it, and `install.sh` puts it in `~/.local/share/tearsheet`. `tools/model.py` makes it again from OpenCLIP's published weights. Without it everything works except finding by description and by likeness.

## Put it on GitHub

`./up.sh` (on Windows `up.cmd`) merges an update file if there is one, commits, and pushes to a private repository. It asks before each step.

## Where things are

| Path | What it holds |
| --- | --- |
| `src/shelf.rs` | The library: files, the list beside them, thumbnails, and the worker that looks at new pictures |
| `src/eyes.rs` | The search model, run on the processor |
| `src/words.rs`, `assets/vi-en.txt` | Vietnamese searches turned into English ones |
| `src/board.rs`, `BOARD-FORMAT.md` | Boards, and the file that Smock reads |
| `src/host.rs`, `chrome/` | What Chrome talks to, and the extension |
| `src/app.rs`, `src/ui` | The interface |
| `src/vi.txt` | All Vietnamese texts |
| `vendor` | The window library, with better pen support |

A library is an ordinary folder: pictures by month, boards in `Boards`, and one readable list in `.tearsheet/list.jsonl`. Thumbnails and what the model saw lie elsewhere and can be made again at any time.

The name is only in `src/brand.rs`, `Cargo.toml`, `chrome/`, `packaging/`, `install.sh` and `up.sh`.

## License

MIT, see [LICENSE](LICENSE). What it is made with: [LICENSES.txt](LICENSES.txt).
