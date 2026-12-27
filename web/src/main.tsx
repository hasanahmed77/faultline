import { StrictMode } from "react";
import { createRoot } from "react-dom/client";

import { App } from "./App.tsx";
import "./style.css";
import init from "./wasm/faultline_web.js";

const root = createRoot(document.getElementById("root")!);

// Downloads the compiled Rust code. Nothing in it can be called before this is done.
init().then(
  () =>
    root.render(
      <StrictMode>
        <App />
      </StrictMode>,
    ),
  (error: unknown) => {
    console.error(error);
    root.render(<p className="loading">The simulator couldn't start. Reload the page to try again.</p>);
  },
);
