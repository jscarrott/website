---
title: Technical Leadership
---
- Planning a migration: I wanted to avoid switching the entire intrusion detection agent over to Rust in a single release. We replaced one Python component at a time, putting each new component into service while the rest of the agent kept running.
- Introducing AI coding agents: When colleagues ask how I work with Claude Code and Codex, I start with the tests. Once I have a plan, I ask the agent to write a test. I run it and check that it fails for the reason I expect before asking the agent to implement the change.
- Designing for offline use: A release plan that assumes a permanent connection to the cloud leaves out trains on isolated networks. I made offline updates part of the roadmap and brought cloud, on-site and air-gapped installations into a common release process.
- Limiting the impact of faults: Restarting the whole agent when one monitor fails would interrupt every other monitor. I designed the agent to restart just the failed monitor so the others keep inspecting traffic.
- Sharing engineering practice: At Helitune, I led the move from TFS to Git. I taught colleagues how to use distributed version control, introduced code review and set up continuous integration so the team could check changes before release.
