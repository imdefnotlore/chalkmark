# Contributing

Bug reports, ideas and pull requests are welcome. If you haven't contributed to a project before, this is a fine place to start.

## Set up

Install [Rust](https://rustup.rs), then:

```
cargo run
cargo test
```

Set `CHALKMARK_HOME` to an empty folder to keep your own boards out of the way while you work.

## Where things are

| Folder | Holds |
| --- | --- |
| `src/board` | Questions, marks, layout, the eraser, undo and saving |
| `src/app` | The window: canvas, toolbar, marking column, panels and backgrounds |
| `src/claude` | What Claude is told, the tools it can use, and the API conversation |
| `src/link` | The connection to the Claude desktop app |
| `src/tools` | Calculator, graphs, units and formulas |

## Easy places to start

- Add formulas or units in `src/tools`
- Add a board colour in `src/app/panels.rs`
- Add a shape in `src/board/shapes.rs`

## Before you open a pull request

```
cargo fmt
cargo clippy --all-targets
cargo test
```

- Keep one change to a pull request, and say what it fixes.
- Add a test when you change how something behaves.
- For anything visual, include a picture. `CHALKMARK_SHOTS=some/folder cargo test` saves one of each screen.
- Never commit an API key.

## Reporting a bug

Say what you did, what you expected and what happened, with your operating system. If a page shows the problem, attach a copy from **Save**, **Save a copy to share**. Look through it first, since it contains everything on the page.
