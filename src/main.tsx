import React from "react";
import ReactDOM from "react-dom/client";
import { trackFocusModality } from "@/lib/focus-modality";
import { hideWebviewMenu } from "@/lib/webview-menu";
import App from "./App";
import "./index.css";

hideWebviewMenu();
trackFocusModality();
ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>
    <App />
  </React.StrictMode>,
);
