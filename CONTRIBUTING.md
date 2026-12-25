# Contributing

Bug reports, ideas and pull requests are welcome.

## Set up

```
npm install
npm run dev
```

The board opens at http://localhost:5340. To work on the Claude desktop connection, run `npm run build` and `npm start` instead, which serves the built app at http://127.0.0.1:5350.

## Before you open a pull request

```
npm run build
npm test
```

- Keep one change to a pull request, and say what it fixes.
- Add a test when you change the calculator, the board file format, the teacher or the server.
- Check anything visual on a bright background and a dark one, and at phone width.
- Never commit an API key. The tests look for one.

## Reporting a bug

Say what you did, what you expected and what happened, with your browser and operating system. If a board shows the problem, attach a copy from **Save**, **Save a copy**. Look through it first, since it contains everything you wrote.
