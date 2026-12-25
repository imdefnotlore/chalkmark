# Chalkmark

A blackboard that marks your work. Write a question, work it out underneath with the pens, and the marking appears beside it: a tick or a cross, the slip circled where it happened, and a hint if you want one.

![Three questions on the board, one ticked and one with the mistake circled](docs/board.png)

It's a native app written in Rust, for Windows, macOS and Linux. The board and tools work offline. Marking and chat use Claude, through the Claude desktop app or your own API key.

## Get it

Download the file for your computer from [Releases](https://github.com/imdefnotlore/chalkmark/releases), unzip it and open Chalkmark. The downloads aren't signed yet, so Windows and macOS will ask you to confirm the first time.

Or build it yourself with [Rust](https://rustup.rs):

```
cargo run --release
```

On Linux, building also needs `libxkbcommon-dev`, `libwayland-dev` and `libdbus-1-dev`.

## What it does

**The board**
- Seven pens in three widths, with pen pressure, an eraser, and typing anywhere on the board
- Lines, arrows, boxes and circles
- Maths tidies itself as you type, so `x^2` becomes x²
- As many pages as you like, all saved on your computer

**Questions**
- Type them, or paste a list
- Add a photo or PDF of a question paper and have it written out in order
- Ask for questions on a topic

**Marking**
- See what was read from your handwriting, and correct it if it's wrong
- Get a hint, or have the answer worked through on the board with drawings
- Ask anything else about a question, or chat in the Claude tab

**Your background**
- Any colour, picture, GIF or video, darkened until your writing is easy to read
- Plain, squared, lined or dotted
- Video needs [ffmpeg](https://ffmpeg.org) installed

**Tools**
- Calculator, unit converter, formulas, graphs drawn on the board, timer, stopwatch, and a random picker
- Save a page as a picture, or save a copy to open on another computer

## Connect Claude

### With the Claude desktop app

1. In Chalkmark, press **Claude**, then **Connect**. This adds Chalkmark to the Claude app's settings and keeps a backup of them.
2. Quit the Claude app fully and open it again.
3. In a chat, say **"Watch my Chalkmark board"**.

The buttons on the board now go to that chat. You can also ask it directly: "Mark question 2", "Put 5 questions about gravitation on my board", "Draw a diagram for question 3". Watching uses your Claude plan's limits, so tell it to stop when you're done.

### With your own API key

Press **Claude** and paste a key from the [Claude Console](https://platform.claude.com/settings/keys). Anthropic bills your account for what you use.

- The key is kept in your system's password store and is only sent to Anthropic.
- Opus 5.6, the default model, needs an account with 30-day data retention.
- If the chosen model turns a request down, Anthropic may answer it with another Claude model. Haiku doesn't do this.

### What gets sent

Marking a question sends that question and a picture of its part of the board, never your background. The connection to the desktop app stays on your own computer and is protected by a token.

Marking can be wrong. Check anything that matters.

## Shortcuts

| Key | Does |
| --- | --- |
| `P` `E` `T` `L` | Pen, eraser, type, line |
| `1` to `7` | Pen colour |
| `Page Up` `Page Down` | Scroll |
| `Ctrl+Z` `Ctrl+Y` | Undo, redo |
| `Esc` | Close a panel |

## Help out

Contributions are welcome, including first ones. See [CONTRIBUTING.md](CONTRIBUTING.md) for how the code is laid out, and the [good first issues](https://github.com/imdefnotlore/chalkmark/labels/good%20first%20issue) for somewhere to start.

## Licence

[MIT](LICENSE), copyright 2026 Gloomhaus. The fonts, Kalam, Hind and STIX Two, use the SIL Open Font License.
