import { createRoot } from "react-dom/client";
import "@m3e/web/theme";
import "./icons";
import "./styles.css";
import { App } from "./App";

createRoot(document.getElementById("root")!).render(<App />);
