# Talx: rules for agents

## Sharing the computer with other agents

Several agents, often from different projects, work on one machine at the same time. Once, eleven browser and Rust jobs ran together on a 4-core, 8 GB machine. Minutes later its memory was full and every agent on it was stopped.

- Start heavy work through the shared queue: `node tools/heavy-slot.mjs <command>`. That means any script that opens a browser, and `cargo build`, `check`, `clippy` and `test`, including throwaway scripts kept outside this repo.
- "Waiting for one" means other jobs are ahead of yours, not that yours is stuck. Put time limits inside the queue so waiting does not use them up: `node tools/heavy-slot.mjs timeout 500 cargo test`.
- Take every page and screen size you need in one browser run instead of starting a browser for each.
- Reuse the existing `target` folder. A second one repeats the whole build and takes gigabytes of disk.
