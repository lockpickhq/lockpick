# Vite + React + Firebase (fixed)

The same notes app as `vite-firebase-vulnerable`, written safely: the AI call goes through a Cloud Function and the rules check the signed-in user. Lockpick should report nothing here.

Everything that looks like a key in this folder is **fake** (made up for the
demo; none of them work anywhere).

```sh
cargo run -- scan examples/vite-firebase-safe
```
