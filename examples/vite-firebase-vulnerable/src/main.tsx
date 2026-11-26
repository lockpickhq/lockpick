import { createRoot } from "react-dom/client";
import { summarize } from "./lib/ai";

function App() {
  return <button onClick={() => summarize("hello").then(alert)}>Summarize</button>;
}

createRoot(document.getElementById("root")!).render(<App />);
