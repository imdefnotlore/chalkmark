# Chalkmark

A blackboard on any background you like. Write your questions, work them out in chalk, and get them marked beside your working. When something goes wrong, the teacher circles the spot and can draw the explanation on the board.

It connects to the Claude desktop app, so you can use it without an API key.

![A question on the board with the mistake circled and the marking beside it](docs/board.jpg)

## What it does

**Your background**
- Use your own picture, GIF or video, or one of the three built in
- The buttons and panels take their colour from it
- Darken or blur it until your chalk is easy to read

**The board**
- Draw with chalk, a mouse, a finger or a pressure-sensitive pen
- Type anywhere, with maths symbols (`x^2` becomes x²)
- Lines, arrows, rectangles, ellipses, and an eraser that leaves a little dust
- Plain, squared, lined or dotted board, zoom, undo, and as many boards as you like

**Questions**
- Write or paste them, one per line
- Read them from a photo of a worksheet
- Have some set for you on a topic

**Marking**
- Mark one question or all of them
- See what the teacher read, and correct it if it misread your writing
- Ask for a hint, a worked explanation on the board, or anything else
- Mark yourself, which needs no key

**Tools**
- Calculator, graph plotter, timer, unit converter, formulas, and a dice, coin and name picker
- Save as a picture, print, or save a copy to open on another computer

## Run it

You need [Node.js](https://nodejs.org) 22 or newer.

```
npm install
npm run build
npm start
```

Your browser opens the board at http://127.0.0.1:5350. Boards and backgrounds are saved in that browser.

## Get it marked

The board and tools work on their own. For marking, hints and drawing, pick one of these.

### With the Claude desktop app

1. Run `npm run connect`. This adds Chalkmark to the Claude app's settings and keeps a backup of them.
2. Quit the Claude app fully, then open it again.
3. In a chat, say **"Open my Chalkmark board"**.

Then ask for what you want: "Mark question 2", "Put 5 questions about fractions on my board", "Draw me a diagram for question 3".

Say **"Watch my Chalkmark board"** to have the Mark, Hint, Show me and Ask buttons go to that chat. Watching uses up your Claude plan's limits, so tell it to stop when you're done.

`npm run disconnect` removes it. If port 5350 is taken, set `CHALKMARK_PORT` for both the Claude app and `npm start`.

### With your own API key

Press **Teacher**, choose **My API key** and paste one from the [Claude Console](https://platform.claude.com/settings/keys). Anthropic bills your account for what you use. Opus 5.6, the default model, needs an account with 30-day data retention.

- The key goes from your browser to Anthropic and nowhere else.
- It is forgotten when you close the tab, unless you tick **Remember the key on this device**. Then it stays in that browser's storage, so don't tick it on a shared computer.
- Never put a key in the code. `npm test` fails if it finds one.

### What gets sent

Marking a question sends that question and a picture of its part of the board. Your background is never sent. The connection to the desktop app only listens on your own computer and turns away requests from other websites.

Marking can be wrong. Check anything that matters.

## Shortcuts

| Key | Does |
| --- | --- |
| `C` `E` `T` | Chalk, eraser, type |
| `L` `A` `R` `O` | Line, arrow, rectangle, ellipse |
| `Shift` while drawing | Straight angles, squares and circles |
| `1` to `6` | Chalk colour |
| `[` `]` | Thinner, thicker |
| `H`, or hold `Space` | Move the board |
| `+` `-` `0` | Zoom in, out, fit |
| `N` | Add questions |
| `Ctrl+Z` `Ctrl+Y` | Undo, redo |

## Working on it

```
npm run dev
npm test
npm run typecheck
```

`src/board` draws the board, `src/look` handles backgrounds, `src/teacher` talks to the API, `src/bridge` and `server` connect the desktop app, `src/tools` holds the calculator and graph, and `src/ui` is the interface. See [CONTRIBUTING.md](CONTRIBUTING.md) to help out.

## Licence

[MIT](LICENSE), copyright 2026 Gloomhaus. The fonts, Edu AU VIC WA NT Hand and Atkinson Hyperlegible Next, use the SIL Open Font License.
