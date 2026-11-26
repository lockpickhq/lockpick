import { createRoot } from "react-dom/client";
import { summarize } from "./lib/firebase";

function App() {
  return <button onClick={() => summarize({ text: "hello" }).then((r) => alert(r.data))}>Summarize</button>;
}

createRoot(document.getElementById("root")!).render(<App />);
