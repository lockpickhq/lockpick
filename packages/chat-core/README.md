# chat-core

The local chat's logic (no DOM, no network), shared by the site
(`apps/site/src/scripts/chat.ts`, tested by `apps/site/scripts/test-chat.mjs`)
and the desktop app's "Ask Lockpick" panel. It has its own `tsconfig.json` so
each app can bundle it without the other app's dependencies.
