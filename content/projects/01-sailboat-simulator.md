---
title: Author
org: STDA Sailboat Simulator
location: GitHub
date: 2023 – Present
emoji: "⛵"
accent: orange
demo: sail
---
- Ported a six-degree-of-freedom sailboat model to Rust and added route following, nautical charts and tools to calibrate the model against sailing data.
- Extracted heading control and sail trim into one no_std Rust crate shared by the simulator (f64) and nRF52840 firmware (f32).
- Built a hardware-in-the-loop test rig. The simulator sends sensor readings over USB to the board, where Embassy firmware returns rudder and sail commands.
