# Noiverb

- Every change reaches `main` through a pull request, one per piece of work, so the history can be followed. Open the PR and merge it yourself once its checks pass; no review is required.
- Agents that test the app file what they find as GitHub issues (`gh issue create`); work is picked up from the issue list.
- The name appears in `app/src-tauri/tauri.conf.json`, the install scripts and the workflows; keep it out of code.
- Language-specific code lives only in language packs. The core handles "audio in, lines of tokens out" and must not assume Japanese.
- Current state and decisions are in `IMPLEMENTATION_LOG.md`.
