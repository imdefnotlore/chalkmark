import "@fontsource-variable/atkinson-hyperlegible-next/wght.css";
import "@fontsource-variable/edu-au-vic-wa-nt-hand/wght.css";
import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { App } from "./App";
import { connectBridge } from "./bridge/bridge";
import { BOARD_FONT } from "./board/layout";
import { hydrate } from "./store";
import "./styles.css";

const fonts = [500, 600].map((weight) => document.fonts.load(`${weight} 32px ${BOARD_FONT}`));
const patience = new Promise((resolve) => setTimeout(resolve, 1500));

Promise.all([hydrate(), Promise.race([Promise.allSettled(fonts), patience])]).then(() => {
  connectBridge();
  createRoot(document.getElementById("root")!).render(
    <StrictMode>
      <App />
    </StrictMode>,
  );
});
