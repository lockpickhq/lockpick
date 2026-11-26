import { initializeApp } from "firebase/app";
import { getFunctions, httpsCallable } from "firebase/functions";

export const app = initializeApp({
  apiKey: import.meta.env.VITE_FIREBASE_API_KEY,
  projectId: import.meta.env.VITE_FIREBASE_PROJECT_ID,
});

// The OpenAI key lives in the Cloud Function, never in the browser.
export const summarize = httpsCallable<{ text: string }, string>(getFunctions(app), "summarize");
