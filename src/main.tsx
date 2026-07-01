import React from "react";
import ReactDOM from "react-dom/client";
import App from "./App";
import { bootstrapSkinFromStorage } from "./lib/skins";
import "./index.css";

bootstrapSkinFromStorage();

document.addEventListener("contextmenu", (e) => {
  const target = e.target as HTMLElement | null;
  if (target?.closest("[data-allow-context-menu]")) return;
  e.preventDefault();
});

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>
    <App />
  </React.StrictMode>,
);
